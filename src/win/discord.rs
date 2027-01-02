//! The line to the Discord app on this PC. One thread sleeps until Discord or Nova Desk has something to say.
use super::{Pixels, shell, wide};
use crate::{discord::{APP, CLOSE, Call, Message, FRAME, HELLO, PING, PONG, REDIRECT, State, Step, Talk, base64, form, frame, unframe}, settings, update};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, fs, path::PathBuf, sync::mpsc::{Receiver, Sender, TryRecvError, channel}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use windows::{
    Foundation::Uri,
    Storage::Streams::UnicodeEncoding,
    Web::Http::HttpStringContent,
    Win32::{
        Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE, HLOCAL, LocalFree, WAIT_OBJECT_0, WAIT_TIMEOUT},
        Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData},
        Storage::FileSystem::{CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_NONE, OPEN_EXISTING, ReadFile, WriteFile},
        System::{IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED}, Pipes::WaitNamedPipeW, Threading::{CreateEventW, INFINITE, ResetEvent, SetEvent, WaitForMultipleObjects, WaitForSingleObject}, WinRT::{RO_INIT_MULTITHREADED, RoInitialize}},
    },
    core::PCWSTR,
};

pub enum Ask {
    /// The switch in the settings.
    On(bool),
    /// The person pressed Connect.
    Connect,
    Mute,
    Deafen,
    /// Starts sharing this program's window, or what the person picks in Discord, or stops.
    Share(Option<u32>),
    /// The switch for messages in the settings.
    Messages(bool),
    /// Shows this conversation in Discord.
    Chat(String),
    Leave,
    /// Back into the call that was left.
    Rejoin,
}

pub enum News {
    State(State),
    /// The call, and whether the person is muted, deafened and sharing their screen.
    Call(Option<Call>, [bool; 3]),
    /// Discord says there is no call, which is not the same as Discord being gone.
    Left,
    /// Sharing the screen didn't work, and why.
    NoShare(&'static str),
    /// Discord's own window asks what to share.
    Pick,
    /// Whether messages come from here now.
    Messages(bool),
    /// Discord doesn't let messages through, and why.
    NoMessages(&'static str),
    Message(Message, Option<Pixels>),
    /// Someone's picture, by their id and its name.
    Face(String, String, Option<Pixels>),
}

/// How the rest of Nova Desk talks to the thread.
pub struct Discord {
    send: Sender<Ask>,
    ring: isize,
}

impl Discord {
    pub fn listen(tell: impl Fn(News) + Copy + Send + 'static) -> Self {
        Self::start(tell, Ways { pipe: r"\\.\pipe\discord-ipc-".into(), key: settings::folder().join("discord.key"), app: APP, buy })
    }

    fn start(tell: impl Fn(News) + Copy + Send + 'static, ways: Ways) -> Self {
        let (send, asks) = channel();
        let ring = unsafe { CreateEventW(None, false, false, None) }.unwrap_or_default().0 as isize;
        std::thread::spawn(move || {
            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
            }
            Link { tell, ways, asks, ring: HANDLE(ring as _), on: false, wanted: false, said: None, why: String::new(), last: None, share: None, shared: false, read: false, more: false, faces: HashSet::new() }.run();
        });
        Self { send, ring }
    }

    pub fn ask(&self, ask: Ask) {
        let _ = self.send.send(ask);
        unsafe {
            let _ = SetEvent(HANDLE(self.ring as _));
        }
    }
}

/// What a test replaces.
struct Ways {
    pipe: String,
    key: PathBuf,
    app: &'static str,
    buy: fn(&str) -> Result<Token, Trouble>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Token {
    access_token: String,
    refresh_token: String,
    /// Seconds it works for when Discord sends it, and the second it ends once it is kept.
    #[serde(alias = "expires_in")]
    until: u64,
}

enum Trouble {
    /// Discord won't take it, so there is no use in trying again.
    Refused(String),
    Unreachable,
}

/// Why a connection ended.
enum End {
    Closed,
    Off,
    /// The person has to connect again.
    Denied(String),
    /// Discord only takes the question for more permission from a fresh connection.
    Again,
    Gone,
}

/// Why Discord didn't give permission, in words for the person.
fn refusal(why: &str) -> String {
    if why.contains("access_denied") || why.is_empty() {
        "You can connect whenever you like".into()
    } else if why.contains("invalid_scope") {
        // What everyone gets who isn't on the application's list of testers, until Discord has approved it.
        "Only invited testers can connect for now".into()
    } else {
        format!("Discord said: {why}")
    }
}

/// Gets a token from Discord's website.
fn buy(fields: &str) -> Result<Token, Trouble> {
    let ask = || -> windows::core::Result<(bool, String)> {
        let body = HttpStringContent::CreateFromStringWithEncodingAndMediaType(&wide(fields), UnicodeEncoding::Utf8, &"application/x-www-form-urlencoded".into())?;
        let reply = update::client()?.PostAsync(&Uri::CreateUri(&"https://discord.com/api/oauth2/token".into())?, &body)?.join()?;
        Ok((reply.IsSuccessStatusCode()?, reply.Content()?.ReadAsStringAsync()?.join()?.to_string()))
    };
    let (fine, text) = ask().map_err(|_| Trouble::Unreachable)?;
    if fine {
        return serde_json::from_str(&text).map_err(|_| Trouble::Unreachable);
    }
    // Without one of Discord's own errors it is only having a bad moment.
    let said: Value = serde_json::from_str(&text).unwrap_or_default();
    match said["error"].as_str() {
        Some(error) => Err(Trouble::Refused(said["error_description"].as_str().unwrap_or(error).into())),
        None => Err(Trouble::Unreachable),
    }
}

pub(super) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// Numbers nobody can guess.
pub(super) fn random() -> [u8; 32] {
    let mut out = [0; 32];
    unsafe {
        let _ = BCryptGenRandom(None, &mut out, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    }
    out
}

/// Locks text so that only this person on this PC can read it, or unlocks it.
pub(super) fn seal(bytes: &[u8], lock: bool) -> Option<Vec<u8>> {
    unsafe {
        let from = CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr() as _ };
        let mut to = CRYPT_INTEGER_BLOB::default();
        if lock {
            CryptProtectData(&from, PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        } else {
            CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        }
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(to.pbData as _)));
        Some(out)
    }
}

/// Where Discord listens, if it is open.
pub(super) fn find(pipe: &str) -> Option<String> {
    (0..10).map(|i| format!("{pipe}{i}")).find(|p| unsafe { WaitNamedPipeW(&wide(p), 1).as_bool() || GetLastError() != ERROR_FILE_NOT_FOUND })
}

/// The names of the fields in what Discord says and how long their words are, never the words.
fn shape(said: &Value) -> String {
    match said {
        Value::Object(all) => format!("{{{}}}", all.iter().map(|(k, v)| format!("{k}: {}", shape(v))).collect::<Vec<_>>().join(", ")),
        Value::Array(all) => format!("{} of [{}]", all.len(), all.first().map(shape).unwrap_or_default()),
        Value::String(s) => format!("text {}", s.chars().count()),
        other => other.as_bool().map_or_else(|| if other.is_null() { "nothing".into() } else { "number".into() }, |b| b.to_string()),
    }
}

struct Link<T> {
    tell: T,
    ways: Ways,
    asks: Receiver<Ask>,
    ring: HANDLE,
    on: bool,
    wanted: bool,
    said: Option<State>,
    /// What went wrong the last time.
    why: String,
    last: Option<Instant>,
    /// What to share was picked before Discord allowed it, so it counts once it does.
    share: Option<Option<u32>>,
    /// The key that is kept allows sharing.
    shared: bool,
    /// The person wants messages.
    read: bool,
    /// There is a key, but it allows less than is needed now.
    more: bool,
    /// Pictures that were already asked for.
    faces: HashSet<String>,
}

impl<T: Fn(News) + Copy + Send + 'static> Link<T> {
    fn run(mut self) {
        loop {
            // Only ever a name that is looked up, not a connection.
            let wait = if !self.on {
                INFINITE
            } else if let Some(pipe) = find(&self.ways.pipe) {
                // Discord takes two connections a minute.
                let early = self.last.map_or(0, |l| 31_u64.saturating_sub(l.elapsed().as_secs()));
                if self.wanted || (early == 0 && self.token().is_some()) {
                    self.last = Some(Instant::now());
                    self.why.clear();
                    let end = self.talk(&pipe);
                    self.wanted = matches!(end, End::Again);
                    if self.wanted {
                        continue;
                    }
                    (self.share, self.more) = (None, false);
                    (self.tell)(News::Messages(false));
                    (self.tell)(News::Call(None, [false; 3]));
                    match end {
                        End::Closed => return,
                        End::Denied(why) => {
                            let _ = fs::remove_file(&self.ways.key);
                            self.why = why;
                        }
                        End::Gone => self.say(State::Lost),
                        End::Off | End::Again => {}
                    }
                    continue;
                }
                let state = if self.token().is_some() { State::Lost } else { State::Ask(self.why.clone()) };
                self.say(state);
                5000
            } else {
                self.say(State::Closed);
                5000
            };
            unsafe { WaitForSingleObject(self.ring, wait) };
            loop {
                match self.asks.try_recv() {
                    Ok(Ask::On(on)) => self.turn(on),
                    Ok(Ask::Connect) => self.wanted = true,
                    Ok(Ask::Messages(on)) => self.read = on,
                    Ok(_) => {}
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return,
                }
            }
        }
    }

    /// Off forgets the permission too, so that nothing of Discord's stays behind.
    fn turn(&mut self, on: bool) {
        if self.on != on {
            self.said = None;
        }
        if !on {
            let _ = fs::remove_file(&self.ways.key);
            let _ = fs::remove_file(self.ways.key.with_extension("log"));
        }
        self.on = on;
    }

    fn say(&mut self, state: State) {
        if self.said.as_ref() != Some(&state) {
            self.said = Some(state.clone());
            (self.tell)(News::State(state));
        }
    }

    fn token(&self) -> Option<Token> {
        serde_json::from_slice(&seal(&fs::read(&self.ways.key).ok()?, false)?).ok()
    }

    /// Buys a token, or a new one for an old one, and keeps it.
    fn buy(&self, fields: &[(&str, &str)]) -> Result<Token, Trouble> {
        let mut token = (self.ways.buy)(&form(&[&[("client_id", self.ways.app)], fields].concat()))?;
        token.until += now();
        if let Some(sealed) = serde_json::to_vec(&token).ok().and_then(|t| seal(&t, true)) {
            let _ = fs::create_dir_all(self.ways.key.parent().unwrap_or(&self.ways.key));
            let _ = fs::write(&self.ways.key, sealed);
        }
        Ok(token)
    }

    fn renew(&self, old: &Token) -> Result<Token, Trouble> {
        self.buy(&[("grant_type", "refresh_token"), ("refresh_token", &old.refresh_token)])
    }

    /// One connection, from hello until either side hangs up.
    fn talk(&mut self, path: &str) -> End {
        let Some(mut pipe) = Pipe::open(path) else { return End::Gone };
        if !pipe.send(HELLO, &json!({ "v": 1, "client_id": self.ways.app })) {
            return End::Gone;
        }
        let (mut talk, mut came, mut renewed, mut left) = (Talk::default(), Vec::new(), false, None::<String>);
        let verifier = base64(&random());
        let challenge = base64(&Sha256::digest(verifier.as_bytes()));
        let (mut signed, mut told) = (false, None);
        // When a window that was picked should be shared by.
        let mut due = None::<Instant>;
        loop {
            let mut steps = Vec::new();
            match pipe.wait(self.ring, &mut came, due.map(|d| d.saturating_duration_since(Instant::now()))) {
                Heard::Late => {
                    due = None;
                    // Discord only takes some programs this way. For the others it asks in its own window.
                    if !talk.sharing {
                        steps.push(talk.toggle_share(None));
                        (self.tell)(News::Pick);
                    }
                }
                Heard::Gone => return End::Gone,
                Heard::Ring => loop {
                    steps.push(match self.asks.try_recv() {
                        Ok(Ask::On(false)) => { self.turn(false); return End::Off }
                        Ok(Ask::Mute) if signed => talk.toggle_mute(),
                        Ok(Ask::Deafen) if signed => talk.toggle_deafen(),
                        Ok(Ask::Share(what)) if signed && talk.can_share => self.start_share(&mut talk, what, &mut due),
                        Ok(Ask::Share(what)) if signed => { (self.share, self.more) = (Some(what), true); return End::Again }
                        Ok(Ask::Messages(on)) => {
                            // Every change in the settings sends it again.
                            if std::mem::replace(&mut self.read, on) == on || !signed {
                                continue;
                            }
                            if on && !talk.can_read {
                                self.more = true;
                                return End::Again;
                            }
                            if !talk.can_read {
                                continue;
                            }
                            (self.tell)(News::Messages(on));
                            talk.follow_messages(on)
                        }
                        Ok(Ask::Chat(channel)) if signed => talk.open_chat(&channel),
                        Ok(Ask::Leave) if signed => talk.leave(),
                        Ok(Ask::Rejoin) if signed => match &left { Some(id) => talk.join(id), None => continue },
                        Ok(_) => continue,
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => return End::Closed,
                    });
                },
                Heard::More => loop {
                    let (kind, said) = match unframe(&mut came) {
                        Ok(Some(one)) => one,
                        Ok(None) => break,
                        Err(()) => return End::Gone,
                    };
                    match kind {
                        PING => if !pipe.send(PONG, &said) { return End::Gone },
                        // 4000 is a number that Discord doesn't know.
                        CLOSE if said["code"] == 4000 => return End::Denied("Discord doesn't know this version of Nova Desk".into()),
                        CLOSE => return End::Gone,
                        FRAME if said["evt"] == "READY" => match self.token().filter(|_| !self.more) {
                            Some(token) if token.until > now() + 3600 => steps.push(talk.sign_in(&token.access_token)),
                            Some(_) => steps.push(Step::Expired),
                            None => {
                                // Only what the calls need, or a no to the rest would mean a second question right away.
                                steps.push(talk.ask_permission(self.ways.app, &challenge, self.more && (self.shared || self.share.is_some()), self.more && self.read));
                                self.say(State::Waiting);
                            }
                        },
                        FRAME => {
                            self.learn(&said);
                            steps.extend(talk.hear(&said));
                        }
                        _ => {}
                    }
                },
            }
            for step in steps {
                let fresh = match step {
                    Step::Send(text) => {
                        if !pipe.send(FRAME, &text) {
                            return End::Gone;
                        }
                        continue;
                    }
                    Step::Ready => {
                        signed = true;
                        self.say(State::In);
                        self.shared = talk.can_share;
                        if self.read && !talk.can_read {
                            self.no_messages("Turn Discord messages on again to let Discord ask you");
                        }
                        let follow = self.read.then(|| talk.follow_messages(true));
                        (self.tell)(News::Messages(self.read));
                        let share = self.share.take().map(|what| self.start_share(&mut talk, what, &mut due));
                        for step in follow.into_iter().chain(share) {
                            if let Step::Send(text) = step && !pipe.send(FRAME, &text) {
                                return End::Gone;
                            }
                        }
                        continue;
                    }
                    Step::Message(message) => {
                        let tell = self.tell;
                        // A picture can take a moment, and calls don't wait for it.
                        std::thread::spawn(move || {
                            let face = message.face.as_ref().and_then(|u| update::fetch(u, |_| {}).ok()).and_then(|b| shell::picture(&b, 128));
                            tell(News::Message(message, face));
                        });
                        continue;
                    }
                    // Not a program that Discord takes, so it asks in its own window.
                    Step::Refused(why) if why.starts_with("TOGGLE_SCREENSHARE") && due.is_some() => {
                        self.note(&why);
                        due = Some(Instant::now());
                        continue;
                    }
                    Step::Refused(why) => {
                        self.note(&why);
                        if why.starts_with("TOGGLE_SCREENSHARE") {
                            (self.tell)(News::NoShare("Discord didn't allow it. Use its own button for now"));
                        }
                        continue;
                    }
                    Step::Denied(why) => {
                        self.note(&format!("AUTHORIZE: {why}"));
                        let unknown = why.contains("invalid_scope");
                        if std::mem::take(&mut self.more) && let Some(old) = self.token() {
                            // The calls go on as before, with the key that was there.
                            if self.share.take().is_some() {
                                (self.tell)(News::NoShare(if unknown { "Discord hasn't given Nova Desk this button yet" } else { "Discord didn't get a yes from you. Try once more" }));
                            } else {
                                self.no_messages(if unknown { "Discord hasn't given this to Nova Desk yet" } else { "Discord didn't get a yes from you. Try once more" });
                            }
                            if let Step::Send(text) = talk.sign_in(&old.access_token) && !pipe.send(FRAME, &text) {
                                return End::Gone;
                            }
                            continue;
                        }
                        return End::Denied(refusal(&why));
                    }
                    Step::Exchange(code) => self.buy(&[("grant_type", "authorization_code"), ("code", &code), ("code_verifier", &verifier), ("redirect_uri", REDIRECT)]),
                    Step::Expired => match self.token() {
                        Some(old) if !renewed => { renewed = true; self.renew(&old) }
                        _ => return End::Denied("Connect again to see your calls".into()),
                    },
                };
                let more = std::mem::take(&mut self.more);
                match fresh {
                    Err(_) if more && let Some(old) = self.token() => {
                        if self.share.take().is_some() {
                            (self.tell)(News::NoShare("Discord can't be reached right now"));
                        } else {
                            self.no_messages("Discord can't be reached right now");
                        }
                        if let Step::Send(text) = talk.sign_in(&old.access_token) && !pipe.send(FRAME, &text) {
                            return End::Gone;
                        }
                    }
                    Ok(token) => if let Step::Send(text) = talk.sign_in(&token.access_token) && !pipe.send(FRAME, &text) { return End::Gone },
                    Err(Trouble::Refused(why)) => {
                        self.note(&format!("token: {why}"));
                        return End::Denied(if renewed { "Connect again to see your calls".into() } else { format!("Discord said: {why}") });
                    }
                    Err(Trouble::Unreachable) => return End::Gone,
                }
            }
            if signed && talk.known {
                if let Some(call) = &talk.call {
                    left = Some(call.id.clone());
                    self.fetch_faces(call);
                }
                let now = (talk.call.clone(), [talk.muted, talk.deafened, talk.sharing]);
                if told.as_ref() != Some(&now) {
                    if now.0.is_none() {
                        (self.tell)(News::Left);
                    }
                    (self.tell)(News::Call(now.0.clone(), now.1));
                    told = Some(now);
                }
            }
        }
    }

    /// Without a program Discord asks what to share. With one it gets a moment to start before it asks after all.
    fn start_share(&self, talk: &mut Talk, what: Option<u32>, due: &mut Option<Instant>) -> Step {
        if !talk.sharing {
            match what {
                Some(_) => *due = Some(Instant::now() + Duration::from_secs(5)),
                None => (self.tell)(News::Pick),
            }
        }
        talk.toggle_share(what)
    }

    fn no_messages(&mut self, why: &'static str) {
        self.read = false;
        (self.tell)(News::NoMessages(why));
    }

    /// The pictures of the ones that fit in the notch, each only once.
    fn fetch_faces(&mut self, call: &Call) {
        for (id, name) in call.members.iter().take(crate::discord::SHOWN).filter_map(|m| Some((m.id.clone(), m.avatar.clone()?))) {
            if self.faces.insert(format!("{id}/{name}")) {
                let tell = self.tell;
                std::thread::spawn(move || {
                    let found = update::fetch(&format!("https://cdn.discordapp.com/avatars/{id}/{name}.png?size=128"), |_| {}).ok().and_then(|b| shell::picture(&b, 128));
                    tell(News::Face(id, name, found));
                });
            }
        }
    }

    /// To find out if Discord tells who is being rung. Only on a PC where somebody made this file, and not for a release.
    fn learn(&self, said: &Value) {
        let (cmd, evt) = (said["cmd"].as_str().unwrap_or(""), said["evt"].as_str().unwrap_or(""));
        if (cmd.contains("VOICE_CHANNEL") || evt.starts_with("VOICE_")) && let Ok(mut file) = fs::OpenOptions::new().append(true).open(self.ways.key.with_file_name("call-fields.txt")) {
            use std::io::Write;
            let _ = writeln!(file, "{} {cmd} {evt} {}", now(), shape(&said["data"]));
        }
    }

    /// The last thing Discord refused, to find out why something doesn't work.
    fn note(&self, why: &str) {
        let _ = fs::write(self.ways.key.with_extension("log"), why);
    }
}

pub(super) enum Heard {
    More,
    Ring,
    /// Nothing happened for as long as it was told to wait.
    Late,
    Gone,
}

pub(super) struct Pipe {
    line: HANDLE,
    came: HANDLE,
    sent: HANDLE,
    /// Windows writes here while the thread sleeps, so neither may move or go before the reading has stopped.
    buffer: Box<[u8; 16384]>,
    reading: Box<OVERLAPPED>,
    busy: bool,
}

impl Pipe {
    pub(super) fn open(path: &str) -> Option<Self> {
        unsafe {
            let line = CreateFileW(&wide(path), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_NONE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).ok()?;
            let event = || CreateEventW(None, true, false, None).unwrap_or_default();
            Some(Self { line, came: event(), sent: event(), buffer: Box::new([0; 16384]), reading: Box::default(), busy: false })
        }
    }

    pub(super) fn send(&mut self, kind: u32, what: &Value) -> bool {
        unsafe {
            let (bytes, mut size) = (frame(kind, &what.to_string()), 0);
            let mut job = OVERLAPPED { hEvent: self.sent, ..Default::default() };
            (WriteFile(self.line, Some(&bytes), None, Some(&mut job)).is_ok() || GetLastError() == ERROR_IO_PENDING) && GetOverlappedResult(self.line, &job, &mut size, true).is_ok()
        }
    }

    /// Sleeps until Discord says something, which is added to `to`, until `ring`, or for no longer than `most`.
    pub(super) fn wait(&mut self, ring: HANDLE, to: &mut Vec<u8>, most: Option<Duration>) -> Heard {
        unsafe {
            if !self.busy {
                let _ = ResetEvent(self.came);
                *self.reading = OVERLAPPED { hEvent: self.came, ..Default::default() };
                if ReadFile(self.line, Some(&mut self.buffer[..]), None, Some(&mut *self.reading)).is_err() && GetLastError() != ERROR_IO_PENDING {
                    return Heard::Gone;
                }
                self.busy = true;
            }
            match WaitForMultipleObjects(&[ring, self.came], false, most.map_or(INFINITE, |m| m.as_millis() as u32)) {
                WAIT_OBJECT_0 => return Heard::Ring,
                WAIT_TIMEOUT => return Heard::Late,
                _ => {}
            }
            self.busy = false;
            let mut size = 0;
            if GetOverlappedResult(self.line, &*self.reading, &mut size, false).is_err() || size == 0 {
                return Heard::Gone;
            }
            to.extend_from_slice(&self.buffer[..size as usize]);
            Heard::More
        }
    }
}

impl Drop for Pipe {
    fn drop(&mut self) {
        unsafe {
            if self.busy {
                let _ = CancelIoEx(self.line, Some(&*self.reading));
                let _ = GetOverlappedResult(self.line, &*self.reading, &mut 0, true);
            }
            for handle in [self.line, self.came, self.sent] {
                let _ = CloseHandle(handle);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::Mutex, time::Duration};
    use windows::Win32::{Storage::FileSystem::PIPE_ACCESS_DUPLEX, System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PIPE_TYPE_BYTE}};

    static HEARD: Mutex<Vec<String>> = Mutex::new(Vec::new());

    fn wait_for(what: &str) {
        let end = Instant::now() + Duration::from_secs(10);
        while !HEARD.lock().unwrap().iter().any(|h| h.contains(what)) {
            assert!(Instant::now() < end, "no {what} in {:?}", HEARD.lock().unwrap());
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Plays Discord's part: signs in by way of permission, and is in a call with one other person.
    fn stand_in(line: HANDLE) {
        let (mut came, mut signed) = (Vec::new(), false);
        let say = |kind, what: Value| unsafe {
            WriteFile(line, Some(&frame(kind, &what.to_string())), Some(&mut 0), None).unwrap();
        };
        loop {
            while let Some((kind, said)) = unframe(&mut came).unwrap() {
                let (cmd, args) = (said["cmd"].as_str().unwrap_or(""), &said["args"]);
                HEARD.lock().unwrap().push(format!("{kind} {cmd} {args}"));
                let data = match (kind, cmd) {
                    (HELLO, _) => {
                        say(PING, json!({ "n": 1 }));
                        say(FRAME, json!({ "cmd": "DISPATCH", "evt": "READY", "data": { "v": 1 } }));
                        continue;
                    }
                    (PONG, _) => continue,
                    (_, "AUTHORIZE") if signed => {
                        say(FRAME, json!({ "cmd": cmd, "evt": "ERROR", "data": { "message": "Already authenticated" }, "nonce": said["nonce"] }));
                        continue;
                    }
                    (_, "AUTHORIZE") if args["scopes"].as_array().unwrap().len() > 4 => {
                        say(FRAME, json!({ "cmd": cmd, "evt": "ERROR", "data": { "message": "OAuth2 Error: invalid_scope" }, "nonce": said["nonce"] }));
                        continue;
                    }
                    (_, "AUTHORIZE") => json!({ "code": "the code" }),
                    (_, "AUTHENTICATE") => { signed = true; json!({ "user": { "id": "1" }, "scopes": [] }) }
                    (_, "GET_VOICE_SETTINGS") => json!({ "mute": false, "deaf": false }),
                    (_, "SET_VOICE_SETTINGS") => args.clone(),
                    (_, "GET_SELECTED_VOICE_CHANNEL") => json!({ "id": "9", "name": "General", "voice_states": [{ "nick": "Maya", "user": { "id": "2" }, "voice_state": {} }] }),
                    (_, "SELECT_VOICE_CHANNEL") => Value::Null,
                    _ => json!({}),
                };
                say(FRAME, json!({ "cmd": cmd, "data": data, "evt": null, "nonce": said["nonce"] }));
            }
            let (mut part, mut size) = ([0; 4096], 0);
            if unsafe { ReadFile(line, Some(&mut part), Some(&mut size), None) }.is_err() {
                return;
            }
            came.extend_from_slice(&part[..size as usize]);
        }
    }

    #[test]
    fn a_refusal_is_put_in_plain_words() {
        assert_eq!(refusal("OAuth2 Error: invalid_scope: The requested scope is invalid"), "Only invited testers can connect for now");
        assert_eq!(refusal("OAuth2 Error: access_denied"), "You can connect whenever you like");
        assert_eq!(refusal("odd"), "Discord said: odd");
    }

    #[test]
    fn signs_in_and_follows_the_call() {
        let name = format!(r"\\.\pipe\nova-desk-test-{}-", std::process::id());
        // More than one, because asking for more takes a fresh connection.
        for _ in 0..3 {
            let line = unsafe { CreateNamedPipeW(&wide(format!("{name}0")), PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE, 3, 65536, 65536, 0, None) };
            assert!(!line.is_invalid());
            let line = line.0 as isize;
            std::thread::spawn(move || {
                let line = HANDLE(line as _);
                let _ = unsafe { ConnectNamedPipe(line, None) };
                stand_in(line);
            });
        }
        let key = std::env::temp_dir().join(format!("nova-desk-test-{}.key", std::process::id()));
        // A run that failed can have left one.
        let _ = fs::remove_file(&key);
        let buy = |fields: &str| {
            HEARD.lock().unwrap().push(format!("bought {fields}"));
            Ok(Token { access_token: "opens".into(), refresh_token: "again".into(), until: 604800 })
        };
        let tell = |news| HEARD.lock().unwrap().push(match news {
            News::State(state) => format!("{state:?}"),
            News::Left => "left".into(),
            News::Call(call, [muted, deafened, sharing]) => format!("{:?} {muted} {deafened} {sharing}", call.map(|c| (c.name, c.members.len()))),
            News::NoShare(why) => why.into(),
            News::Face(..) => "face".into(),
            News::Pick => "pick".into(),
            News::Messages(on) => format!("messages {on}"),
            News::NoMessages(why) => format!("no messages: {why}"),
            News::Message(message, _) => format!("{message:?}"),
        });
        let discord = Discord::start(tell, Ways { pipe: name, key: key.clone(), app: "77", buy });
        // Nothing is sent to Discord before the person asks for it.
        discord.ask(Ask::On(true));
        wait_for("Ask");
        assert_eq!(HEARD.lock().unwrap().len(), 1);
        discord.ask(Ask::Connect);
        wait_for("Waiting");
        wait_for("bought client_id=77&grant_type=authorization_code&code=the%20code&code_verifier=");
        wait_for("4  ");
        wait_for("In");
        wait_for(r#"Some(("General", 1)) false false"#);
        discord.ask(Ask::Mute);
        wait_for(r#"Some(("General", 1)) true false"#);
        // The stand-in refuses to hand out more than calls, and the call goes on.
        HEARD.lock().unwrap().clear();
        discord.ask(Ask::Share(Some(7)));
        wait_for("hasn't given Nova Desk this button");
        wait_for(r#"Some(("General", 1))"#);
        HEARD.lock().unwrap().clear();
        discord.ask(Ask::Messages(true));
        wait_for("no messages: Discord hasn't given this");
        wait_for(r#"Some(("General", 1))"#);
        discord.ask(Ask::Leave);
        wait_for("None false false");
        discord.ask(Ask::Rejoin);
        wait_for(r#"SELECT_VOICE_CHANNEL {"channel_id":"9"}"#);
        // The key is kept, and not in plain text.
        let kept = fs::read(&key).unwrap();
        assert!(!String::from_utf8_lossy(&kept).contains("opens"));
        let token: Token = serde_json::from_slice(&seal(&kept, false).unwrap()).unwrap();
        assert!(token.access_token == "opens" && token.until > now());
        discord.ask(Ask::On(false));
        let end = Instant::now() + Duration::from_secs(5);
        while key.exists() {
            assert!(Instant::now() < end, "off has to forget the key");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
