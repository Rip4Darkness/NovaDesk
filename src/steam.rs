//! Steam's own text files: which games are installed and how long they were played.
use std::{collections::HashMap, fs, path::{Path, PathBuf}};

#[derive(Debug, PartialEq)]
pub enum Node {
    Text(String),
    Group(HashMap<String, Node>),
}

impl Node {
    /// Steam changes the case of its keys between versions, so they are kept in lower case.
    pub fn get(&self, path: &[&str]) -> Option<&Node> {
        path.iter().try_fold(self, |node, key| match node {
            Node::Group(map) => map.get(&key.to_lowercase()),
            Node::Text(_) => None,
        })
    }
    pub fn text(&self, path: &[&str]) -> Option<&str> {
        match self.get(path)? {
            Node::Text(t) => Some(t),
            Node::Group(_) => None,
        }
    }
    pub fn items(&self) -> impl Iterator<Item = (&String, &Node)> {
        match self { Node::Group(map) => Some(map.iter()), Node::Text(_) => None }.into_iter().flatten()
    }
}

pub fn parse(text: &str) -> Node {
    let mut words = Words(text.chars().peekable());
    Node::Group(group(&mut words, 0))
}

struct Words<'a>(std::iter::Peekable<std::str::Chars<'a>>);
enum Word { Text(String), Open, Close }

impl Iterator for Words<'_> {
    type Item = Word;
    fn next(&mut self) -> Option<Word> {
        loop {
            match self.0.next()? {
                '{' => return Some(Word::Open),
                '}' => return Some(Word::Close),
                '/' if self.0.peek() == Some(&'/') => while self.0.next()? != '\n' {},
                '"' => {
                    let mut out = String::new();
                    loop {
                        match self.0.next()? {
                            '"' => return Some(Word::Text(out)),
                            '\\' => out.push(self.0.next()?),
                            c => out.push(c),
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

fn group(words: &mut Words, depth: usize) -> HashMap<String, Node> {
    let mut map = HashMap::new();
    while let Some(Word::Text(key)) = words.next() {
        match words.next() {
            Some(Word::Text(value)) => map.insert(key.to_lowercase(), Node::Text(value)),
            Some(Word::Open) if depth < 32 => map.insert(key.to_lowercase(), Node::Group(group(words, depth + 1))),
            _ => break,
        };
    }
    map
}

#[derive(Clone, Debug, PartialEq)]
pub struct Installed {
    pub id: u32,
    pub name: String,
    pub played: u64,
    pub minutes: u32,
    pub cover: Option<PathBuf>,
}

impl Installed {
    pub fn detail(&self) -> String {
        match self.minutes {
            0 => "Installed".into(),
            1 => "1 minute played".into(),
            m if m < 120 => format!("{m} minutes played"),
            m => format!("{} hours played", m / 60),
        }
    }
}

/// The best picture Steam keeps of a game. Older ones sit next to each other, newer ones in a folder for the game,
/// and the newest in another folder inside that one with a code for a name.
fn cover(art: &Path, id: u32) -> Option<PathBuf> {
    let inside = |folder: &Path| fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).collect::<Vec<_>>();
    let own = inside(&art.join(id.to_string()));
    let mut files: Vec<PathBuf> = own.iter().filter(|p| p.is_dir()).flat_map(|p| inside(p)).chain(own.iter().filter(|p| p.is_file()).cloned()).collect();
    files.sort();
    ["library_600x900.jpg", "library_capsule.jpg", "header.jpg", "library_header.jpg"].iter().find_map(|name| {
        files.iter().find(|p| p.file_name().is_some_and(|n| n == *name)).cloned().or_else(|| Some(art.join(format!("{id}_{name}"))).filter(|p| p.exists()))
    })
}

/// Installed games, the most recently played first.
pub fn games(steam: &Path) -> Vec<Installed> {
    let read = |p: PathBuf| fs::read_to_string(p).ok().map(|t| parse(&t));
    let mut folders = vec![steam.to_path_buf()];
    if let Some(file) = read(steam.join("steamapps/libraryfolders.vdf"))
        && let Some(list) = file.get(&["libraryfolders"]) {
            folders.extend(list.items().filter_map(|(_, f)| f.text(&["path"])).map(PathBuf::from));
        }
    // Every account that has signed in on this PC has its own play times. The longest one is kept.
    let mut times: HashMap<u32, (u64, u32)> = HashMap::new();
    for user in fs::read_dir(steam.join("userdata")).into_iter().flatten().flatten() {
        let Some(file) = read(user.path().join("config/localconfig.vdf")) else { continue };
        let Some(apps) = file.get(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"]) else { continue };
        for (id, app) in apps.items() {
            let Ok(id) = id.parse() else { continue };
            let number = |key| app.text(&[key]).and_then(|t| t.parse::<u64>().ok()).unwrap_or(0);
            let best = times.entry(id).or_default();
            *best = (best.0.max(number("LastPlayed")), best.1.max(number("Playtime") as u32));
        }
    }
    let mut found: Vec<Installed> = Vec::new();
    for folder in folders {
        for file in fs::read_dir(folder.join("steamapps")).into_iter().flatten().flatten() {
            let name = file.file_name().to_string_lossy().to_lowercase();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            let Some(app) = read(file.path()) else { continue };
            let (Some(id), Some(name)) = (app.text(&["AppState", "appid"]).and_then(|i| i.parse().ok()), app.text(&["AppState", "name"])) else { continue };
            // Steam lists its own shared files and tools like games.
            if found.iter().any(|g| g.id == id) || name.starts_with("Steamworks") || name.starts_with("Proton") || name.starts_with("Steam Linux") {
                continue;
            }
            let (played, minutes) = times.get(&id).copied().unwrap_or_default();
            let cover = cover(&steam.join("appcache/librarycache"), id);
            found.push(Installed { id, name: name.into(), played, minutes, cover });
        }
    }
    found.sort_by(|a, b| b.played.cmp(&a.played).then(a.name.cmp(&b.name)));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_format() {
        let node = parse("// note\n\"Root\"\n{\n \"Path\" \"C:\\\\Games\" \"In\" { \"a\" \"1\" } }");
        assert_eq!(node.text(&["root", "path"]), Some("C:\\Games"));
        assert_eq!(node.text(&["Root", "in", "A"]), Some("1"));
        assert_eq!(parse("\"cut").items().count(), 0);
    }

    #[test]
    fn lists_games_by_last_played() {
        let root = std::env::temp_dir().join(format!("nova-desk-steam-{}", std::process::id()));
        let write = |p: &str, t: &str| {
            let p = root.join(p);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, t).unwrap();
        };
        write("steamapps/appmanifest_10.acf", r#""AppState" { "appid" "10" "name" "Old Game" }"#);
        write("steamapps/appmanifest_20.acf", r#""AppState" { "appid" "20" "name" "New Game" }"#);
        write("steamapps/appmanifest_30.acf", r#""AppState" { "appid" "30" "name" "Steamworks Common Redistributables" }"#);
        write("userdata/1/config/localconfig.vdf", r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" { "20" { "LastPlayed" "99" "Playtime" "150" } } } } } }"#);
        write("appcache/librarycache/10_header.jpg", "");
        write("appcache/librarycache/20/0a1b/library_capsule.jpg", "");
        write("appcache/librarycache/20/header.jpg", "");
        let list = games(&root);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(list.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["New Game", "Old Game"]);
        assert!(list[0].cover.as_ref().unwrap().ends_with("20/0a1b/library_capsule.jpg"));
        assert!(list[1].cover.as_ref().unwrap().ends_with("10_header.jpg"));
        assert_eq!(list[0].detail(), "2 hours played");
    }
}
