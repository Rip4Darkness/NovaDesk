//! What Nova Desk and the Discord app on this PC say to each other: who is in the call, and mute, deafen and leave.
//! It goes through Discord's own connection for other apps, never a bot. Nothing here touches Windows, so it can be tested.
use serde_json::{Value, json};

/// Nova Desk's own number at Discord. It isn't a secret.
pub const APP: &str = "1588793629743517718";
pub const REDIRECT: &str = "http://127.0.0.1/callback";
const CALLS: [&str; 4] = ["identify", "rpc", "rpc.voice.read", "rpc.voice.write"];
/// Discord may not give these.
const READ: &str = "rpc.notifications.read";
const SEE_SHARE: &str = "rpc.screenshare.read";
const SHARE: &str = "rpc.screenshare.write";

/// What the app shows about the connection.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Discord isn't open.
    Closed,
    /// Discord is open, and the person hasn't connected Nova Desk or has taken it back. What went wrong, if anything.
    Ask(String),
    /// Discord shows its own window to say yes in.
    Waiting,
    In,
    /// It will try again by itself.
    Lost,
}

pub const HELLO: u32 = 0;
pub const FRAME: u32 = 1;
pub const CLOSE: u32 = 2;
pub const PING: u32 = 3;
pub const PONG: u32 = 4;
/// How many faces the notch has room for.
pub const SHOWN: usize = 5;
/// More than this is never sent, so it means that the two are out of step.
const MOST: usize = 4 << 20;

/// One message: what kind, how long, and the text.
pub fn frame(kind: u32, text: &str) -> Vec<u8> {
    [&kind.to_le_bytes()[..], &(text.len() as u32).to_le_bytes(), text.as_bytes()].concat()
}

/// Takes the first whole message out of what has arrived. `Err` if it can't be one.
pub fn unframe(from: &mut Vec<u8>) -> Result<Option<(u32, Value)>, ()> {
    let Some(head) = from.first_chunk::<8>() else { return Ok(None) };
    let number = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
    let (kind, long) = (number(0), number(4) as usize);
    if kind > PONG || long > MOST {
        return Err(());
    }
    if from.len() < 8 + long {
        return Ok(None);
    }
    let whole: Vec<u8> = from.drain(..8 + long).skip(8).collect();
    Ok(Some((kind, serde_json::from_slice(&whole).unwrap_or(Value::Null))))
}

/// The letters that web addresses and sign-ins can carry as they are.
pub fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    bytes.chunks(3).flat_map(|c| {
        let all = (c[0] as usize) << 16 | (*c.get(1).unwrap_or(&0) as usize) << 8 | *c.get(2).unwrap_or(&0) as usize;
        (0..=c.len()).map(move |i| LETTERS[all >> (18 - 6 * i) & 63] as char)
    }).collect()
}

/// A form as it is sent to a website.
pub fn form(fields: &[(&str, &str)]) -> String {
    let safe = |s: &str| s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>();
    fields.iter().map(|(k, v)| format!("{}={}", safe(k), safe(v))).collect::<Vec<_>>().join("&")
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub avatar: Option<String>,
    pub muted: bool,
    pub deafened: bool,
    pub speaking: bool,
    /// The person at this PC.
    pub me: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Call {
    pub id: String,
    pub name: String,
    /// The person at this PC first, and then the others in the order Discord gives them.
    pub members: Vec<Member>,
}

#[derive(Debug, PartialEq)]
pub enum Step {
    Send(Value),
    /// The person said yes. This buys a token.
    Exchange(String),
    /// Why there is no permission, in Discord's words.
    Denied(String),
    /// Something that was asked didn't work, and why.
    Refused(String),
    /// The token no longer works.
    Expired,
    /// Someone wrote something that Discord would notify about.
    Message(Message),
    Ready,
}

/// What a notification from Discord says. It is shown and then forgotten.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Message {
    pub channel: String,
    pub title: String,
    pub text: String,
    /// Where the sender's picture is.
    pub face: Option<String>,
}

/// A call that is going, written down so that its time survives a restart of Nova Desk.
#[derive(Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Going {
    pub id: String,
    /// Both in seconds since 1970.
    pub began: i64,
    pub seen: i64,
}

impl Going {
    /// The same call if it was there a moment ago, otherwise a new one.
    pub fn again(&self, id: &str, now: i64) -> Going {
        let same = self.id == id && (0..180).contains(&(now - self.seen)) && self.began <= now;
        Going { id: id.into(), began: if same { self.began } else { now }, seen: now }
    }
}

/// Everything known about the call, kept up to date by what Discord says.
#[derive(Default)]
pub struct Talk {
    me: String,
    pub call: Option<Call>,
    pub muted: bool,
    pub deafened: bool,
    /// The person shares their screen, as far as Discord tells.
    pub sharing: bool,
    /// Discord allows the button for it.
    pub can_share: bool,
    /// Discord allows reading its notifications.
    pub can_read: bool,
    /// Discord has said whether there is a call.
    pub known: bool,
    sent: u32,
}

const IN_CALL: [&str; 5] = ["VOICE_STATE_CREATE", "VOICE_STATE_UPDATE", "VOICE_STATE_DELETE", "SPEAKING_START", "SPEAKING_STOP"];

impl Talk {
    fn say(&mut self, cmd: &str, args: Value, evt: Option<&str>) -> Step {
        self.sent += 1;
        let mut all = json!({ "cmd": cmd, "args": args, "nonce": self.sent.to_string() });
        if let Some(evt) = evt {
            all["evt"] = evt.into();
        }
        Step::Send(all)
    }

    /// Discord shows its own window for this, where the person says yes or no.
    pub fn ask_permission(&mut self, app: &str, challenge: &str, share: bool, read: bool) -> Step {
        let scopes = [&CALLS[..], if share { &[SEE_SHARE, SHARE] } else { &[] }, if read { &[READ] } else { &[] }].concat();
        self.say("AUTHORIZE", json!({ "client_id": app, "response_type": "code", "scopes": scopes, "code_challenge": challenge, "code_challenge_method": "S256" }), None)
    }

    pub fn sign_in(&mut self, token: &str) -> Step {
        self.say("AUTHENTICATE", json!({ "access_token": token }), None)
    }

    /// Unmuting while deafened also undeafens, as in Discord.
    pub fn toggle_mute(&mut self) -> Step {
        let args = if self.deafened { json!({ "deaf": false, "mute": false }) } else { json!({ "mute": !self.muted }) };
        self.say("SET_VOICE_SETTINGS", args, None)
    }

    /// Whether the person was muted before is Discord's to remember, because it keeps the two apart.
    pub fn toggle_deafen(&mut self) -> Step {
        let args = json!({ "deaf": !self.deafened });
        self.say("SET_VOICE_SETTINGS", args, None)
    }

    /// Shares this program's window, or lets the person pick in Discord without one. Stops when something is shared already.
    pub fn toggle_share(&mut self, process: Option<u32>) -> Step {
        self.say("TOGGLE_SCREENSHARE", process.filter(|_| !self.sharing).map_or(json!({}), |pid| json!({ "pid": pid })), None)
    }

    pub fn follow_messages(&mut self, on: bool) -> Step {
        self.say(if on { "SUBSCRIBE" } else { "UNSUBSCRIBE" }, json!({}), Some("NOTIFICATION_CREATE"))
    }

    /// Shows this conversation in Discord.
    pub fn open_chat(&mut self, channel: &str) -> Step {
        self.say("SELECT_TEXT_CHANNEL", json!({ "channel_id": channel }), None)
    }

    pub fn leave(&mut self) -> Step {
        self.say("SELECT_VOICE_CHANNEL", json!({ "channel_id": null }), None)
    }

    pub fn join(&mut self, id: &str) -> Step {
        self.say("SELECT_VOICE_CHANNEL", json!({ "channel_id": id }), None)
    }

    pub fn hear(&mut self, said: &Value) -> Vec<Step> {
        let (cmd, evt, data) = (said["cmd"].as_str().unwrap_or(""), said["evt"].as_str().unwrap_or(""), &said["data"]);
        self.known |= cmd == "GET_SELECTED_VOICE_CHANNEL";
        match (cmd, evt) {
            ("AUTHORIZE", "ERROR") => vec![Step::Denied(data["message"].as_str().unwrap_or("").into())],
            ("AUTHORIZE", _) => data["code"].as_str().map(|c| Step::Exchange(c.into())).into_iter().collect(),
            ("AUTHENTICATE", "ERROR") => vec![Step::Expired],
            ("AUTHENTICATE", _) => {
                self.me = data["user"]["id"].as_str().unwrap_or("").into();
                let may = |scope: &str| data["scopes"].as_array().is_some_and(|all| all.iter().any(|s| s == scope));
                (self.can_share, self.can_read) = (may(SHARE), may(READ));
                let mut steps = vec![
                    Step::Ready,
                    self.say("SUBSCRIBE", json!({}), Some("VOICE_CHANNEL_SELECT")),
                    self.say("SUBSCRIBE", json!({}), Some("VOICE_SETTINGS_UPDATE")),
                    self.say("GET_VOICE_SETTINGS", json!({}), None),
                    self.say("GET_SELECTED_VOICE_CHANNEL", json!({}), None),
                ];
                if may(SEE_SHARE) {
                    steps.push(self.say("SUBSCRIBE", json!({}), Some("SCREENSHARE_STATE_UPDATE")));
                }
                steps
            }
            (_, "ERROR") => vec![Step::Refused(format!("{cmd}: {} {}", data["code"], data["message"]))],
            ("DISPATCH", "VOICE_CHANNEL_SELECT") => match data["channel_id"].as_str() {
                Some(_) => vec![self.say("GET_SELECTED_VOICE_CHANNEL", json!({}), None)],
                None => self.enter(None),
            },
            ("GET_SELECTED_VOICE_CHANNEL" | "SELECT_VOICE_CHANNEL", _) => {
                let call = data["id"].as_str().map(|id| {
                    let mut members: Vec<Member> = data["voice_states"].as_array().into_iter().flatten().filter_map(|m| member(m, &self.me)).collect();
                    members.sort_by_key(|m| !m.me);
                    // A call between friends has no name of its own.
                    let name = data["name"].as_str().filter(|n| !n.is_empty()).map_or_else(|| {
                        members.iter().filter(|m| !m.me).map(|m| m.name.as_str()).collect::<Vec<_>>().join(", ")
                    }, Into::into);
                    Call { id: id.into(), name, members }
                });
                self.enter(call)
            }
            ("GET_VOICE_SETTINGS" | "SET_VOICE_SETTINGS", _) | ("DISPATCH", "VOICE_SETTINGS_UPDATE") => {
                self.muted = data["mute"].as_bool().unwrap_or(self.muted);
                self.deafened = data["deaf"].as_bool().unwrap_or(self.deafened);
                Vec::new()
            }
            ("DISPATCH", "NOTIFICATION_CREATE") => {
                let word = |k: &str| data[k].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
                // Only ever a picture from Discord itself, in a kind that every Windows can draw.
                let face = data["icon_url"].as_str().filter(|u| u.starts_with("https://cdn.discordapp.com/")).map(|u| u.replace(".webp", ".png"));
                vec![Step::Message(Message { channel: word("channel_id"), title: word("title"), text: word("body"), face })]
            }
            ("DISPATCH", "SCREENSHARE_STATE_UPDATE") => {
                self.sharing = data["active"].as_bool().unwrap_or(false);
                Vec::new()
            }
            ("DISPATCH", "VOICE_STATE_CREATE" | "VOICE_STATE_UPDATE") => {
                if let (Some(call), Some(mut new)) = (&mut self.call, member(data, &self.me)) {
                    match call.members.iter_mut().find(|m| m.id == new.id) {
                        Some(old) => {
                            new.speaking = old.speaking;
                            *old = new;
                        }
                        None => call.members.insert(if new.me { 0 } else { call.members.len() }, new),
                    }
                }
                Vec::new()
            }
            ("DISPATCH", "VOICE_STATE_DELETE") => {
                if let (Some(call), Some(id)) = (&mut self.call, data["user"]["id"].as_str()) {
                    call.members.retain(|m| m.id != id);
                }
                Vec::new()
            }
            ("DISPATCH", "SPEAKING_START" | "SPEAKING_STOP") => {
                if let Some(one) = self.call.as_mut().and_then(|c| c.members.iter_mut().find(|m| Some(m.id.as_str()) == data["user_id"].as_str())) {
                    one.speaking = evt == "SPEAKING_START";
                }
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// Goes to another call or to none, and follows what happens there instead.
    fn enter(&mut self, call: Option<Call>) -> Vec<Step> {
        let (old, new) = (self.call.as_ref().map(|c| c.id.clone()), call.as_ref().map(|c| c.id.clone()));
        self.call = call;
        if old == new {
            return Vec::new();
        }
        self.sharing = false;
        let mut steps = Vec::new();
        for (cmd, id) in [("UNSUBSCRIBE", old), ("SUBSCRIBE", new)] {
            if let Some(id) = id {
                steps.extend(IN_CALL.map(|evt| self.say(cmd, json!({ "channel_id": id }), Some(evt))));
            }
        }
        steps
    }
}

fn member(from: &Value, me: &str) -> Option<Member> {
    let (user, state) = (&from["user"], &from["voice_state"]);
    let is = |k: &str| state[k].as_bool().unwrap_or(false);
    let name = [&from["nick"], &user["global_name"], &user["username"]].into_iter().find_map(|n| n.as_str().filter(|n| !n.is_empty()))?;
    let id = user["id"].as_str()?;
    Some(Member {
        id: id.into(), me: id == me, name: name.into(), avatar: user["avatar"].as_str().map(Into::into),
        muted: is("mute") || is("self_mute") || is("suppress"), deafened: is("deaf") || is("self_deaf"), speaking: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(id: &str, nick: &str, muted: bool) -> Value {
        json!({ "nick": nick, "user": { "id": id, "username": "user", "avatar": null }, "voice_state": { "self_mute": muted, "self_deaf": false, "mute": false, "deaf": false, "suppress": false } })
    }

    fn signed_in() -> Talk {
        let mut talk = Talk::default();
        let steps = talk.hear(&json!({ "cmd": "AUTHENTICATE", "data": { "user": { "id": "1" } }, "evt": null }));
        assert_eq!((&steps[0], steps.len()), (&Step::Ready, 5));
        talk
    }

    fn in_call() -> Talk {
        let mut talk = signed_in();
        let steps = talk.hear(&json!({ "cmd": "GET_SELECTED_VOICE_CHANNEL", "data": { "id": "9", "name": "General", "voice_states": [person("1", "Me", false), person("2", "Maya", true)] } }));
        assert_eq!(steps.len(), 5);
        talk
    }

    #[test]
    fn a_call_keeps_its_time_through_a_restart() {
        let old = Going { id: "9".into(), began: 1000, seen: 4000 };
        assert_eq!(old.again("9", 4020), Going { id: "9".into(), began: 1000, seen: 4020 });
        // Another call, or the same one joined again much later.
        assert_eq!(old.again("8", 4020).began, 4020);
        assert_eq!(old.again("9", 9000).began, 9000);
        assert_eq!(Going::default().again("9", 50).began, 50);
    }

    #[test]
    fn takes_messages_apart() {
        let mut bytes = [frame(FRAME, r#"{"a":1}"#), frame(PING, "{}")].concat();
        let last = bytes.pop().unwrap();
        assert_eq!(unframe(&mut bytes), Ok(Some((FRAME, json!({ "a": 1 })))));
        assert_eq!(unframe(&mut bytes), Ok(None));
        bytes.push(last);
        assert_eq!(unframe(&mut bytes), Ok(Some((PING, json!({})))));
        assert!(bytes.is_empty());
        assert_eq!(unframe(&mut frame(77, "")), Err(()));
    }

    #[test]
    fn writes_sign_in_text() {
        assert_eq!(base64(b"any carnal pleas"), "YW55IGNhcm5hbCBwbGVhcw");
        assert_eq!(base64(&[0xfb, 0xff]), "-_8");
        assert_eq!(form(&[("a", "http://x/y"), ("b", "1")]), "a=http%3A%2F%2Fx%2Fy&b=1");
    }

    #[test]
    fn reads_a_message() {
        let mut talk = Talk::default();
        let steps = talk.hear(&json!({ "cmd": "DISPATCH", "evt": "NOTIFICATION_CREATE", "data": { "channel_id": "5", "title": "Maya", "body": "on\ntonight?", "icon_url": "https://cdn.discordapp.com/avatars/2/a.webp?size=128" } }));
        assert_eq!(steps, [Step::Message(Message { channel: "5".into(), title: "Maya".into(), text: "on tonight?".into(), face: Some("https://cdn.discordapp.com/avatars/2/a.png?size=128".into()) })]);
        let steps = talk.hear(&json!({ "cmd": "DISPATCH", "evt": "NOTIFICATION_CREATE", "data": { "title": "Maya", "body": "", "icon_url": "http://elsewhere/a.png" } }));
        assert!(matches!(&steps[0], Step::Message(m) if m.face.is_none()));
    }

    #[test]
    fn shares_a_window_and_stops() {
        let mut talk = Talk::default();
        let args = |step| match step { Step::Send(text) => text["args"].clone(), other => panic!("{other:?}") };
        assert_eq!(args(talk.toggle_share(Some(7))), json!({ "pid": 7 }));
        talk.sharing = true;
        assert_eq!(args(talk.toggle_share(Some(7))), json!({}));
    }

    #[test]
    fn follows_a_call() {
        let mut talk = in_call();
        let names = |t: &Talk| t.call.as_ref().unwrap().members.iter().map(|m| m.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&talk), ["Me", "Maya"]);
        talk.hear(&json!({ "cmd": "DISPATCH", "evt": "VOICE_STATE_CREATE", "data": person("3", "Leo", false) }));
        assert_eq!(names(&talk), ["Me", "Maya", "Leo"]);
        talk.hear(&json!({ "cmd": "DISPATCH", "evt": "SPEAKING_START", "data": { "user_id": "3" } }));
        // Someone who mutes is still shown as speaking until Discord says otherwise.
        talk.hear(&json!({ "cmd": "DISPATCH", "evt": "VOICE_STATE_UPDATE", "data": person("3", "Leo", true) }));
        let leo = talk.call.as_ref().unwrap().members[2].clone();
        assert!(leo.speaking && leo.muted);
        talk.hear(&json!({ "cmd": "DISPATCH", "evt": "VOICE_STATE_DELETE", "data": person("2", "Maya", true) }));
        assert_eq!(names(&talk), ["Me", "Leo"]);
        // Leaving stops listening to that channel.
        let steps = talk.hear(&json!({ "cmd": "DISPATCH", "evt": "VOICE_CHANNEL_SELECT", "data": { "channel_id": null } }));
        assert!(talk.call.is_none() && steps.len() == 5);
    }

    #[test]
    fn a_call_without_a_name_is_called_after_the_others() {
        let mut talk = signed_in();
        talk.hear(&json!({ "cmd": "GET_SELECTED_VOICE_CHANNEL", "data": { "id": "9", "name": "", "voice_states": [person("1", "Me", false), person("2", "Maya", false), person("3", "Leo", false)] } }));
        assert_eq!(talk.call.unwrap().name, "Maya, Leo");
    }

    #[test]
    fn mutes_and_deafens_like_discord() {
        let args = |s: Step| match s { Step::Send(v) => v["args"].clone(), _ => Value::Null };
        let mut talk = in_call();
        assert_eq!(args(talk.toggle_mute()), json!({ "mute": true }));
        talk.hear(&json!({ "cmd": "DISPATCH", "evt": "VOICE_SETTINGS_UPDATE", "data": { "mute": true, "deaf": true } }));
        assert_eq!(args(talk.toggle_mute()), json!({ "mute": false, "deaf": false }));
        assert_eq!(args(talk.toggle_deafen()), json!({ "deaf": false }));
    }

    #[test]
    fn shares_only_with_permission() {
        let scopes = |s: Step| match s { Step::Send(v) => v["args"]["scopes"].as_array().unwrap().len(), _ => 0 };
        let mut talk = in_call();
        assert!(!talk.can_share);
        assert_eq!((scopes(talk.ask_permission("7", "c", true, true)), scopes(talk.ask_permission("7", "c", false, false))), (7, 4));
        let steps = talk.hear(&json!({ "cmd": "AUTHENTICATE", "data": { "user": { "id": "1" }, "scopes": [SEE_SHARE, SHARE] }, "evt": null }));
        assert!(talk.can_share && steps.len() == 6);
        talk.hear(&json!({ "cmd": "DISPATCH", "evt": "SCREENSHARE_STATE_UPDATE", "data": { "active": true } }));
        assert!(talk.sharing);
        talk.hear(&json!({ "cmd": "DISPATCH", "evt": "VOICE_CHANNEL_SELECT", "data": { "channel_id": null } }));
        assert!(!talk.sharing);
    }

    #[test]
    fn an_error_changes_nothing() {
        let mut talk = in_call();
        let refused = talk.hear(&json!({ "cmd": "SELECT_VOICE_CHANNEL", "evt": "ERROR", "data": { "code": 5003, "message": "in a call" } }));
        assert_eq!(refused, [Step::Refused("SELECT_VOICE_CHANNEL: 5003 \"in a call\"".into())]);
        assert!(talk.call.is_some());
        assert_eq!(talk.hear(&json!({ "cmd": "AUTHORIZE", "evt": "ERROR", "data": { "message": "no" } })), [Step::Denied("no".into())]);
        assert_eq!(talk.hear(&json!({ "cmd": "AUTHENTICATE", "evt": "ERROR", "data": {} })), [Step::Expired]);
    }
}
