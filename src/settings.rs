//! What the person chose, kept in one small JSON file.
use crate::{board, zones};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::{BTreeMap, BTreeSet}, fs, io, path::{Path, PathBuf}};

/// The place of the last theme in the list in `theme.slint`.
pub const THEMES: i32 = 9;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Data {
    pub show: bool,
    pub games: bool,
    pub hover: bool,
    pub shape: i32,
    /// The display's own id, so it is still right after monitors are unplugged or reordered.
    pub display: String,
    /// Where the notch sits along the top edge, from the left corner (0) to the right one (1).
    pub spot: f32,
    pub stay: f32,
    /// How long a Windows notification is there, in seconds.
    pub note_stay: f32,
    pub small: f32,
    pub big: f32,
    pub calls: bool,
    /// Windows notifications out of the notch: 0 off, 1 from every app, 2 from the picked ones.
    pub notices: i32,
    /// The picked apps, by the id Windows gives them.
    pub notice_apps: BTreeSet<String>,
    pub reminders: bool,
    pub boot: bool,
    pub tray: bool,
    pub sounds: bool,
    pub beta: bool,
    pub jarvis: bool,
    pub discord: bool,
    /// Discord's messages come from Discord itself, with the sender's picture. It has to allow that, so this starts off.
    pub messages: bool,
    /// Nova Desk on the person's Discord profile, where others see it, so this starts off.
    pub activity: bool,
    /// Chat apps whose messages show with the sender's picture, by the words in `chats::CHATS`.
    pub chats: BTreeSet<String>,
    pub steam: bool,
    /// The apps with a spot in the notch's top row, at most two.
    pub spots: Vec<String>,
    /// Who the ask box on the home page asks, as in `chats::HELPERS`.
    pub helper: i32,
    /// Lyrics in the notch while music plays. They come from the internet, so this starts off.
    pub lyrics: bool,
    /// The screen recorder takes what the PC plays, and the microphone.
    pub rec_sound: bool,
    pub rec_mic: bool,
    pub theme: i32,
    pub welcomed: bool,
    /// How long the focus timer runs, in minutes.
    pub focus: u32,
    /// Apps pinned in the notch, by the id Windows gives them.
    pub pinned: Vec<String>,
    /// Which games the Steam page lists: recent, all or hidden.
    pub game_filter: i32,
    /// Games hidden (true) or shown again (false) in Nova Desk, by Steam's number for them.
    pub games_hidden: BTreeMap<u32, bool>,
    /// Only the shortcuts that were changed.
    pub binds: BTreeMap<String, String>,
    /// Shortcuts that are switched off. They keep their keys for when they come back on.
    pub binds_off: BTreeSet<String>,
    /// Small pop-ups in the resting notch that are switched off.
    pub pills_off: BTreeSet<String>,
    /// Widgets that are on the taskbar.
    pub widgets: BTreeSet<String>,
    /// Where a widget was dragged to, from the taskbar's left edge. The others line up by themselves.
    pub widgets_at: BTreeMap<String, f32>,
    pub widgets_locked: bool,
    /// Names beside the batteries, and not only icons.
    pub battery_names: bool,
    /// The boxes on the home page.
    pub board: Vec<board::Spot>,
    /// The places on the clock page.
    pub zones: Vec<zones::Zone>,
}

impl Default for Data {
    fn default() -> Self {
        Data {
            show: true, games: true, hover: false, shape: 0, display: String::new(), spot: 0.5, stay: 5.0, note_stay: 7.0, small: 100.0, big: 100.0,
            calls: true, notices: 0, notice_apps: BTreeSet::new(), reminders: true, boot: false, tray: true, sounds: false, beta: false,
            jarvis: true, discord: true, messages: false, activity: false, chats: BTreeSet::new(), steam: true, spots: vec!["discord".into(), "steam".into()], helper: 0, lyrics: false, rec_sound: true, rec_mic: false, theme: 2, welcomed: false, focus: 25, pinned: Vec::new(),
            game_filter: 1, games_hidden: BTreeMap::new(), binds: BTreeMap::new(), binds_off: BTreeSet::new(), pills_off: BTreeSet::new(),
            widgets: BTreeSet::new(), widgets_at: BTreeMap::new(), widgets_locked: false, battery_names: false, board: board::usual(), zones: Vec::new(),
        }
    }
}

impl Data {
    /// A hand-edited or imported file can hold anything, so every number is pulled back into its range.
    pub fn tidy(mut self) -> Self {
        let fit = |v: f32, low: f32, high: f32, usual: f32| if v.is_finite() { v.clamp(low, high) } else { usual };
        self.focus = self.focus.clamp(1, 99);
        self.stay = fit(self.stay, 0.25, 30.0, 5.0);
        self.note_stay = fit(self.note_stay, 1.0, 30.0, 7.0);
        self.spot = fit(self.spot, 0.0, 1.0, 0.5);
        self.small = fit(self.small, 80.0, 150.0, 100.0);
        self.big = fit(self.big, 60.0, 150.0, 100.0);
        self.shape = self.shape.clamp(0, 2);
        self.game_filter = self.game_filter.clamp(0, 2);
        self.notices = self.notices.clamp(0, 2);
        self.theme = self.theme.clamp(0, THEMES);
        // It was only about headphones once.
        if self.pills_off.remove("head") {
            self.pills_off.insert("device".into());
        }
        self.widgets_at.retain(|_, x| x.is_finite());
        self.board = board::tidy(self.board);
        self.zones = zones::tidy(self.zones);
        self
    }
}

pub fn folder() -> PathBuf {
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default();
    base.join("NovaDesk")
}

/// A file that can't be read is set aside as `.bad` rather than overwritten.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(text) = fs::read_to_string(path) else { return T::default() };
    serde_json::from_str(&text).unwrap_or_else(|_| {
        let _ = fs::rename(path, path.with_extension("bad"));
        T::default()
    })
}

/// Written beside the old file and then swapped in, so a power cut can't leave half a file.
pub fn save<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let fresh = path.with_extension("new");
    fs::write(&fresh, serde_json::to_string_pretty(value)?)?;
    fs::File::options().write(true).open(&fresh)?.sync_all()?;
    fs::rename(&fresh, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("nova-desk-test-{}-{name}.json", std::process::id()))
    }

    #[test]
    fn survives_a_round_trip() {
        let path = spot("round");
        let mut data = Data { theme: 5, stay: 0.25, ..Data::default() };
        data.binds.insert("mute".into(), "Ctrl + Alt + M".into());
        save(&path, &data).unwrap();
        assert_eq!(load::<Data>(&path), data);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn older_files_get_new_defaults() {
        let data: Data = serde_json::from_str(r#"{"theme": 3}"#).unwrap();
        assert_eq!(data, Data { theme: 3, ..Data::default() });
    }

    #[test]
    fn broken_files_are_kept_aside() {
        let path = spot("broken");
        fs::write(&path, "{ nope").unwrap();
        assert_eq!(load::<Data>(&path), Data::default());
        assert!(path.with_extension("bad").exists());
        fs::remove_file(path.with_extension("bad")).unwrap();
    }

    #[test]
    fn silly_numbers_are_pulled_back() {
        let data = Data { big: 5.0, small: f32::NAN, stay: 900.0, note_stay: 0.0, theme: 99, ..Data::default() }.tidy();
        assert_eq!((data.big, data.small, data.stay, data.note_stay, data.theme), (60.0, 100.0, 30.0, 1.0, THEMES));
    }
}
