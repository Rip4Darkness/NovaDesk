//! Chat apps whose messages show in the notch with the sender's picture. They come as Windows notifications, so nobody
//! has to sign in. Windows hands other apps only the words, and the picture is in the notification's own text, which this reads.

/// (Kept in the settings and found in the app's id, name to show.)
pub const CHATS: [(&str, &str); 4] = [("whatsapp", "WhatsApp"), ("telegram", "Telegram"), ("slack", "Slack"), ("teams", "Teams")];
/// The same for the apps that can be asked something, in the order the ask box has them. Theirs say when a task is done.
pub const HELPERS: [(&str, &str); 2] = [("openai", "ChatGPT"), ("claude", "Claude")];
/// In front of a word in the list of wanted apps: every app with that word in its id.
pub const ANY: char = '*';

/// The word that stands for this app in the wanted ones, if it is there. Phone Link's copies of a phone's apps don't count.
pub fn wanted<'a>(app: &str, mut all: impl Iterator<Item = &'a String>) -> Option<&'a str> {
    let app = app.to_lowercase();
    all.find_map(|w| w.strip_prefix(ANY).filter(|w| app.contains(w) && !app.contains("yourphone")))
}

/// Where the sender's picture is, in what an app gave Windows to show. Apps mark people's pictures as round, and their own logo not.
pub fn face(toast: &str) -> Option<String> {
    let doc = toast.split("<image").skip(1).filter_map(|rest| rest.split('>').next());
    doc.filter_map(|image| {
        let is = |name: &str, what: &str| value(image, name).is_some_and(|v| v.eq_ignore_ascii_case(what));
        (is("placement", "appLogoOverride") && is("hint-crop", "circle")).then(|| value(image, "src")).flatten()
    }).find(|src| !src.is_empty())
}

fn value(tag: &str, name: &str) -> Option<String> {
    let mut from = 0;
    loop {
        let at = from + tag[from..].find(name)?;
        let rest = tag[at + name.len()..].trim_start();
        // Not the end of a longer name, such as the one of "data-src".
        let whole = tag[..at].chars().next_back().is_none_or(char::is_whitespace);
        if let Some(rest) = rest.strip_prefix('=').map(str::trim_start).filter(|_| whole) {
            let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            let text = rest[1..].split(quote).next()?;
            return Some(text.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"));
        }
        from = at + name.len();
    }
}

/// The file behind an address of Windows' own kinds. `data` is where the apps from the Store keep their files.
pub fn file(src: &str, app: &str, data: &std::path::Path) -> Option<std::path::PathBuf> {
    if let Some(rest) = src.strip_prefix("ms-appdata:///") {
        let (kind, rest) = rest.split_once('/')?;
        let folder = match kind { "local" => "LocalState", "temp" => "TempState", "roaming" => "RoamingState", _ => return None };
        let family = app.split_once('!')?.0;
        let rest = plain(rest);
        return (!rest.split(['/', '\\']).any(|p| p == "..")).then(|| data.join("Packages").join(family).join(folder).join(rest.replace('/', "\\")));
    }
    let path = match src.strip_prefix("file:///") { Some(rest) => plain(rest).replace('/', "\\"), None => src.to_string() };
    // Only files on this PC. Anything else would reach out to another one.
    let drive = path.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) && path[1..].starts_with(":\\");
    drive.then(|| path.into())
}

/// Turns %20 and the like back into what they stand for.
fn plain(text: &str) -> String {
    let (bytes, mut out, mut i) = (text.as_bytes(), Vec::new(), 0);
    while i < bytes.len() {
        let code = (bytes[i] == b'%').then(|| bytes.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
        out.push(code.unwrap_or(bytes[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    #[test]
    fn finds_the_face_and_not_the_logo() {
        let toast = |image: &str| format!(r#"<toast><visual><binding template="ToastGeneric"><text>Maya</text>{image}</binding></visual></toast>"#);
        assert_eq!(face(&toast(r#"<image src="a.png"/><image placement="appLogoOverride" hint-crop="circle" src="https://x/y?a=1&amp;b=2"/>"#)).as_deref(), Some("https://x/y?a=1&b=2"));
        assert_eq!(face(&toast(r#"<image placement='appLogoOverride' src='logo.png'/>"#)), None);
        assert_eq!(face(&toast("")), None);
        assert_eq!(face(r#"<image hint-crop="circle" placement="appLogoOverride" data-src="no" src="yes">"#).as_deref(), Some("yes"));
    }

    #[test]
    fn turns_addresses_into_files() {
        let data = Path::new("D");
        assert_eq!(file("file:///C:/a%20b/c.png", "x", data), Some(PathBuf::from(r"C:\a b\c.png")));
        assert_eq!(file(r"C:\a\c.png", "x", data), Some(PathBuf::from(r"C:\a\c.png")));
        assert_eq!(file("ms-appdata:///local/t/1.png", "Chat_1!App", data), Some(data.join("Packages").join("Chat_1").join("LocalState").join(r"t\1.png")));
        for bad in [r"\\other\share\c.png", "file://other/c.png", "ms-appx:///logo.png", "ms-appdata:///local/../../x", "ä"] {
            assert_eq!(file(bad, "Chat_1!App", data), None, "{bad}");
        }
    }

    #[test]
    fn knows_the_wanted_apps() {
        let all = ["*slack".to_string(), "Mail".to_string()];
        assert_eq!(wanted("com.squirrel.Slack.slack", all.iter()), Some("slack"));
        assert_eq!(wanted("Mail", all.iter()), None);
        assert_eq!(wanted("Microsoft.YourPhone_8!com.slack", all.iter()), None);
    }
}
