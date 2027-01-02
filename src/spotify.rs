//! What is said between Nova Desk and Spotify's website, for what Windows can't tell about a song: if the person likes
//! it, what comes next and which device plays.
use crate::discord::form;
use serde_json::Value;

/// The application's number at Spotify. Not a secret.
pub const APP: &str = "a5c42f81618f47909a80c28e1da6ca70";
/// Only what the Music page uses.
pub const SCOPES: &str = "user-read-playback-state user-read-currently-playing user-modify-playback-state user-library-read user-library-modify";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Speaker {
    pub id: String,
    pub name: String,
    pub active: bool,
}

/// What is playing, as Spotify sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub uri: String,
    pub liked: bool,
    /// The next songs with their artists.
    pub next: Vec<(String, String)>,
    pub speakers: Vec<Speaker>,
}

/// Where the browser sends the person back to. Spotify takes any port here, as long as the rest is the one it knows.
pub fn back(port: u16) -> String {
    format!("http://127.0.0.1:{port}/callback")
}

/// The page on which Spotify asks the person.
pub fn permission(app: &str, port: u16, challenge: &str, state: &str) -> String {
    format!("https://accounts.spotify.com/authorize?{}", form(&[
        ("client_id", app), ("response_type", "code"), ("redirect_uri", &back(port)), ("scope", SCOPES), ("state", state),
        ("code_challenge_method", "S256"), ("code_challenge", challenge),
    ]))
}

/// The code in what the browser asks for when it comes back, or why there is none. `None` if it is about something else.
pub fn answer(request: &str, state: &str) -> Option<Result<String, String>> {
    let fields = request.lines().next()?.strip_prefix("GET /callback?")?.split(' ').next()?;
    // Spotify's codes only have characters that stay as they are in an address.
    let field = |name: &str| fields.split('&').find_map(|f| f.strip_prefix(name)?.strip_prefix('='));
    // Anything on this PC could knock, but only the answer to this question knows the state.
    (field("state")? == state).then(|| field("code").map(str::to_string).ok_or_else(|| field("error").unwrap_or_default().to_string()))
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

fn artists(track: &Value) -> String {
    // A podcast has a show instead.
    track["artists"].as_array().map_or_else(|| text(&track["show"]["name"]), |all| all.iter().map(|a| text(&a["name"])).collect::<Vec<_>>().join(", "))
}

/// The song and what follows, from Spotify's queue. Spotify repeats the song over and over when nothing follows.
pub fn queue(said: &Value) -> Option<(String, Vec<(String, String)>)> {
    let now = &said["currently_playing"];
    let uri = text(&now["uri"]);
    let all = said["queue"].as_array().map(Vec::as_slice).unwrap_or_default();
    let next = if all.iter().all(|t| t["uri"] == now["uri"]) { Vec::new() } else { all.iter().take(3).map(|t| (text(&t["name"]), artists(t))).collect() };
    (!uri.is_empty()).then_some((uri, next))
}

/// The devices that can play. Some can't be told to, and those have no id.
pub fn speakers(said: &Value) -> Vec<Speaker> {
    let all = said["devices"].as_array().map(Vec::as_slice).unwrap_or_default();
    all.iter().filter(|d| d["id"].is_string() && d["is_restricted"] != true).map(|d| Speaker { id: text(&d["id"]), name: text(&d["name"]), active: d["is_active"] == true }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn asks_and_hears_back() {
        let page = permission("77", 5123, "ch", "st");
        assert!(page.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A5123%2Fcallback&scope=user-read-playback-state%20"), "{page}");
        assert_eq!(answer("GET /callback?code=a-b_c&state=st HTTP/1.1\r\nHost: x", "st"), Some(Ok("a-b_c".into())));
        assert_eq!(answer("GET /callback?error=access_denied&state=st HTTP/1.1", "st"), Some(Err("access_denied".into())));
        assert_eq!(answer("GET /callback?code=a&state=other HTTP/1.1", "st"), None);
        assert_eq!(answer("GET /favicon.ico HTTP/1.1", "st"), None);
        assert_eq!(answer("", "st"), None);
    }

    #[test]
    fn reads_the_queue() {
        let song = |n: &str| json!({ "uri": format!("spotify:track:{n}"), "name": n, "artists": [{ "name": "A" }, { "name": "B" }] });
        let said = json!({ "currently_playing": song("1"), "queue": [song("2"), { "uri": "x", "name": "Talk", "show": { "name": "Show" } }, song("3"), song("4")] });
        let (uri, next) = queue(&said).unwrap();
        assert_eq!(uri, "spotify:track:1");
        assert_eq!(next, [("2".into(), "A, B".into()), ("Talk".into(), "Show".into()), ("3".into(), "A, B".into())]);
        assert_eq!(queue(&json!({ "currently_playing": song("1"), "queue": [song("1"), song("1")] })).unwrap().1, []);
        assert_eq!(queue(&json!({ "currently_playing": null, "queue": [] })), None);
    }

    #[test]
    fn lists_what_can_play() {
        let said = json!({ "devices": [{ "id": "a", "name": "PC", "is_active": true, "is_restricted": false }, { "id": null, "name": "TV" }, { "id": "c", "name": "Car", "is_restricted": true }] });
        assert_eq!(speakers(&said), [Speaker { id: "a".into(), name: "PC".into(), active: true }]);
    }
}
