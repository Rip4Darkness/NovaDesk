//! The line to Spotify's website, for a person who connected it. One thread, which sleeps until the Music page needs something.
use super::{discord::{now, random, seal}, shell, wide};
use crate::{discord::{base64, form}, settings, spotify::{self, APP, Now}, update};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, io::{Read, Write}, net::TcpListener, path::PathBuf, sync::mpsc::{Receiver, Sender, channel}, time::{Duration, Instant}};
use windows::{
    Foundation::Uri,
    Storage::Streams::UnicodeEncoding,
    Web::Http::{Headers::HttpCredentialsHeaderValue, HttpMethod, HttpRequestMessage, HttpStringContent},
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize},
};

pub enum Ask {
    Connect,
    /// Switched off: the key goes, and with it everything of Spotify's.
    Forget,
    /// What is playing changed, or its page opened.
    Look,
    /// Saves this song to the person's library, or takes it out.
    Like(String, bool),
    /// Plays on this device from now on.
    PlayOn(String),
}

pub enum News {
    /// Connected, or not and what to say about it.
    Ready(bool, &'static str),
    /// The person has to answer in the browser.
    Waiting,
    Now(Option<Now>),
}

#[derive(Clone, Serialize, Deserialize)]
struct Token {
    access_token: String,
    /// Spotify only sends a new one when the old one ends.
    refresh_token: Option<String>,
    #[serde(alias = "expires_in")]
    until: u64,
}

enum Trouble {
    /// The key isn't worth anything any more.
    Refused,
    /// Spotify knows the person, but the application isn't allowed to serve them.
    NotInvited,
    Unreachable,
}

pub fn listen(tell: impl Fn(News) + Copy + Send + 'static) -> Sender<Ask> {
    let (send, asks) = channel();
    std::thread::spawn(move || {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        Link { tell, asks, key: settings::folder().join("spotify.key"), token: None, quiet: None }.run();
    });
    send
}

struct Link<T> {
    tell: T,
    asks: Receiver<Ask>,
    key: PathBuf,
    token: Option<Token>,
    /// Spotify asked for fewer questions.
    quiet: Option<Instant>,
}

impl<T: Fn(News)> Link<T> {
    fn run(mut self) {
        self.token = fs::read(&self.key).ok().and_then(|k| serde_json::from_slice(&seal(&k, false)?).ok());
        (self.tell)(News::Ready(self.token.is_some(), ""));
        while let Ok(ask) = self.asks.recv() {
            let done = match ask {
                Ask::Connect => { self.connect(); Ok(()) }
                Ask::Forget => { self.forget(""); Ok(()) }
                _ if self.token.is_none() || self.quiet.is_some_and(|q| q > Instant::now()) => Ok(()),
                Ask::Look => self.look(),
                Ask::Like(uri, on) => self.ask(if on { "PUT" } else { "DELETE" }, &format!("me/library?{}", form(&[("uris", &uri)])), None).map(|_| ()).or_else(|e| match e {
                    // Shows it as it really is.
                    Trouble::Unreachable => self.look(),
                    e => Err(e),
                }),
                Ask::PlayOn(id) => self.ask("PUT", "me/player", Some(json!({ "device_ids": [id], "play": true }))).and_then(|_| {
                    // The move takes Spotify a moment.
                    std::thread::sleep(Duration::from_millis(700));
                    self.look()
                }),
            };
            match done {
                Err(Trouble::Refused) => self.forget("Spotify ended the connection. Connect again"),
                Err(Trouble::NotInvited) => self.forget("Only invited people can connect for now"),
                _ => {}
            }
        }
    }

    fn forget(&mut self, why: &'static str) {
        self.token = None;
        let _ = fs::remove_file(&self.key);
        (self.tell)(News::Now(None));
        (self.tell)(News::Ready(false, why));
    }

    fn look(&mut self) -> Result<(), Trouble> {
        let now = match spotify::queue(&self.ask("GET", "me/player/queue", None)?) {
            Some((uri, next)) => {
                let liked = self.ask("GET", &format!("me/library/contains?{}", form(&[("uris", &uri)])), None)?[0] == true;
                let speakers = spotify::speakers(&self.ask("GET", "me/player/devices", None)?);
                Some(Now { uri, liked, next, speakers })
            }
            None => None,
        };
        (self.tell)(News::Now(now));
        Ok(())
    }

    /// Opens Spotify's page in the browser, and waits for it to come back to an address only this PC can reach.
    fn connect(&mut self) {
        (self.tell)(News::Waiting);
        let why = match self.permission() {
            Some(Ok(())) => return (self.tell)(News::Ready(true, "")),
            Some(Err(Trouble::Unreachable)) => "Couldn't reach Spotify. Try again",
            Some(Err(_)) => "You can connect whenever you like",
            None => "Spotify didn't answer. Try again",
        };
        self.forget(why);
    }

    fn permission(&mut self) -> Option<Result<(), Trouble>> {
        let door = TcpListener::bind(("127.0.0.1", 0)).ok()?;
        door.set_nonblocking(true).ok()?;
        let port = door.local_addr().ok()?.port();
        let (verifier, state) = (base64(&random()), base64(&random()));
        shell::open(spotify::permission(APP, port, &base64(&Sha256::digest(verifier.as_bytes())), &state), "");
        let until = Instant::now() + Duration::from_secs(180);
        while Instant::now() < until {
            match self.asks.try_recv() {
                Ok(Ask::Forget) => return Some(Err(Trouble::Refused)),
                // Pressed again, so the page is gone.
                Ok(Ask::Connect) => return self.permission(),
                _ => {}
            }
            let Ok((mut guest, _)) = door.accept() else { std::thread::sleep(Duration::from_millis(200)); continue };
            let _ = (guest.set_nonblocking(false), guest.set_read_timeout(Some(Duration::from_secs(2))));
            let mut said = [0; 4096];
            let long = guest.read(&mut said).unwrap_or(0);
            let Some(answer) = spotify::answer(&String::from_utf8_lossy(&said[..long]), &state) else {
                let _ = guest.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                continue;
            };
            let done = answer.map_err(|_| Trouble::Refused).and_then(|code| self.buy(&[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", &spotify::back(port)), ("code_verifier", &verifier)]));
            let words = if done.is_ok() { "Spotify is connected. You can close this tab." } else { "Spotify isn't connected. You can close this tab and try again in Nova Desk." };
            let page = format!("<!doctype html><meta charset=utf-8><title>Nova Desk</title><body style=\"font:20px system-ui;background:#0c1117;color:#fff;display:grid;place-items:center;height:90vh\">{words}");
            let _ = guest.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len()).as_bytes());
            return Some(done);
        }
        None
    }

    /// Gets a key, or a new one for an old one, and keeps it locked.
    fn buy(&mut self, fields: &[(&str, &str)]) -> Result<(), Trouble> {
        let fields = form(&[&[("client_id", APP)], fields].concat());
        let (code, said) = send("POST", "https://accounts.spotify.com/api/token", None, &fields, "application/x-www-form-urlencoded")?;
        match code {
            200 => {}
            400..=403 => return Err(Trouble::Refused),
            _ => return Err(Trouble::Unreachable),
        }
        let mut token: Token = serde_json::from_value(said).map_err(|_| Trouble::Unreachable)?;
        token.until += now();
        if token.refresh_token.is_none() {
            token.refresh_token = self.token.as_ref().and_then(|t| t.refresh_token.clone());
        }
        if let Some(sealed) = serde_json::to_vec(&token).ok().and_then(|t| seal(&t, true)) {
            let _ = fs::create_dir_all(settings::folder());
            let _ = fs::write(&self.key, sealed);
        }
        self.token = Some(token);
        Ok(())
    }

    fn ask(&mut self, method: &str, what: &str, body: Option<Value>) -> Result<Value, Trouble> {
        for again in [false, true] {
            let token = self.token.clone().ok_or(Trouble::Refused)?;
            if again || token.until < now() + 30 {
                let old = token.refresh_token.ok_or(Trouble::Refused)?;
                self.buy(&[("grant_type", "refresh_token"), ("refresh_token", &old)])?;
            }
            let key = self.token.as_ref().map(|t| t.access_token.clone());
            let (code, said) = send(method, &format!("https://api.spotify.com/v1/{what}"), key.as_deref(), &body.as_ref().map(Value::to_string).unwrap_or_default(), "application/json")?;
            match code {
                200..=299 => return Ok(said),
                401 if !again => continue,
                401 => return Err(Trouble::Refused),
                // The same code also means that a device can't do it, which is no reason to let go of the key.
                403 if what.starts_with("me/player/queue") => return Err(Trouble::NotInvited),
                429 => self.quiet = Some(Instant::now() + Duration::from_secs(60)),
                _ => {}
            }
            return Err(Trouble::Unreachable);
        }
        Err(Trouble::Refused)
    }
}

/// The number Spotify answers with, and what it says.
fn send(method: &str, to: &str, key: Option<&str>, body: &str, kind: &str) -> Result<(i32, Value), Trouble> {
    let ask = || -> windows::core::Result<(i32, String)> {
        let what = HttpRequestMessage::Create(&HttpMethod::Create(&method.into())?, &Uri::CreateUri(&wide(to))?)?;
        if let Some(key) = key {
            what.Headers()?.SetAuthorization(&HttpCredentialsHeaderValue::CreateFromSchemeWithToken(&"Bearer".into(), &key.into())?)?;
        }
        if method != "GET" {
            what.SetContent(&HttpStringContent::CreateFromStringWithEncodingAndMediaType(&body.into(), UnicodeEncoding::Utf8, &kind.into())?)?;
        }
        let reply = update::client()?.SendRequestAsync(&what)?.join()?;
        Ok((reply.StatusCode()?.0, reply.Content()?.ReadAsStringAsync()?.join()?.to_string()))
    };
    let (code, said) = ask().map_err(|_| Trouble::Unreachable)?;
    Ok((code, serde_json::from_str(&said).unwrap_or_default()))
}
