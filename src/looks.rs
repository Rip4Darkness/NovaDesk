//! The looks for Windows itself: which Windhawk mods each one needs and how they are set.
//! The mods run inside Windhawk. Nova Desk only changes their settings.

use serde::{Deserialize, Serialize};
use std::borrow::Cow;

pub struct Piece {
    /// The mod's own id in Windhawk.
    pub id: &'static str,
    pub name: &'static str,
    pub what: &'static str,
    /// The setting that changes with the look, and its value for each of `LOOKS`. Empty: the mod is only switched on.
    key: &'static str,
    values: [&'static str; 4],
    /// What else Translucent sets. The other looks leave these the way the person had them.
    pub more: &'static [(&'static str, Setting)],
}

/// Windhawk keeps words and numbers differently.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Setting {
    Word(Cow<'static, str>),
    Number(u32),
}

const fn word(text: &'static str) -> Setting {
    Setting::Word(Cow::Borrowed(text))
}

pub const LOOKS: [&str; 4] = ["Translucent", "Liquid Glass", "Mac Glass", "Tinted Glass"];

pub const PIECES: [Piece; 7] = [
    Piece {
        id: "windows-11-taskbar-styler", name: "Taskbar", what: "Restyles the bar and its buttons", key: "theme",
        values: ["TranslucentTaskbar", "LiquidGlass2", "OS26_Liquid_Glass_variant_ClearMacDock", "TintedGlass"], more: &[],
    },
    Piece {
        id: "windows-11-start-menu-styler", name: "Start menu", what: "Restyles Start and search", key: "theme",
        values: ["LiquidGlass", "LiquidGlass2", "OS26 Tahoe App Launcher_variant_ClearCenter", "TintedGlass"], more: &[],
    },
    Piece {
        id: "windows-11-notification-center-styler", name: "Notifications", what: "Restyles alerts and quick settings", key: "theme",
        values: ["WindowGlass", "LiquidGlass", "OS26 Tahoe Glass", "TintedGlass"], more: &[],
    },
    Piece {
        id: "windows-11-file-explorer-styler", name: "File Explorer", what: "Restyles your folder windows", key: "theme",
        values: ["LiquidGlass", "LiquidGlass", "OS26 Liquid Glass", "TintedGlass"], more: &[],
    },
    Piece {
        id: "translucent-windows", name: "See-through windows", what: "Blurs what is behind your apps", key: "BackgroundEffects.type",
        values: ["acrylicblur", "acrylicblur", "acrylicblur", "acrylicsystem"],
        more: &[
            ("BackgroundEffects.AccentBlurBehind", word("3A232323")), ("RenderingMod.ThemeBackground", Setting::Number(1)), ("RenderingMod.SysColors", Setting::Number(1)),
            ("RenderingMod.AccentColorControls", Setting::Number(1)), ("FlyoutsEffects", Setting::Number(1)), ("ImmersiveDarkTitle", Setting::Number(1)),
            ("ExtendFrame", Setting::Number(1)), ("CornerOption", word("default")),
        ],
    },
    Piece {
        id: "taskbar-dock-animation", name: "Taskbar animation", what: "Icons grow under your mouse, like on a Mac", key: "", values: [""; 4],
        more: &[
            ("AnimationType", Setting::Number(0)), ("MaxScale", Setting::Number(130)), ("EffectRadius", Setting::Number(100)), ("SpacingFactor", Setting::Number(50)),
            ("LerpSpeed", Setting::Number(60)), ("FocusDuration", Setting::Number(150)),
        ],
    },
    Piece {
        id: "taskbar-icon-size", name: "Bigger taskbar icons", what: "A taller bar with larger, sharper icons", key: "", values: [""; 4],
        more: &[("TaskbarHeight", Setting::Number(52)), ("IconSize", Setting::Number(28)), ("TaskbarButtonWidth", Setting::Number(51))],
    },
];

impl Piece {
    pub fn setting(&self, look: usize) -> Option<(&'static str, &'static str)> {
        (!self.key.is_empty()).then(|| (self.key, self.values[look.min(LOOKS.len() - 1)]))
    }

    pub fn key(&self) -> Option<&'static str> {
        (!self.key.is_empty()).then_some(self.key)
    }
}

/// See-through windows paints every app dark by itself, its maker only means it for Windows' dark mode. In light mode the
/// apps keep their dark letters on top of that, and can't be read.
pub const DARK_ONLY: usize = 4;

/// Leaves out what would break this PC. True if that changed anything.
pub fn fit(on: &mut [bool; PIECES.len()], light: bool) -> bool {
    light && std::mem::take(&mut on[DARK_ONLY])
}

/// A mod as Windhawk has it now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub installed: bool,
    pub on: bool,
    pub value: Option<String>,
}

/// Whether Windows still has this look, and nobody has chosen another theme in Windhawk since.
pub fn still(look: usize, now: &[Now]) -> bool {
    PIECES.iter().zip(now).take(4).filter(|(_, n)| n.on).all(|(p, n)| n.value.as_deref() == Some(p.values[look]))
}

impl Piece {
    /// Whether this value came from one of our looks, so it isn't the person's own.
    pub fn is_ours(&self, value: Option<&str>) -> bool {
        self.key.is_empty() || value.is_some_and(|v| self.values.contains(&v))
    }
}

/// What to do, as it is handed to the copy of Nova Desk that runs as administrator. That copy only accepts these words.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    /// None: the person's own settings.
    pub look: Option<usize>,
    pub on: [bool; PIECES.len()],
}

impl Job {
    pub fn words(&self) -> String {
        format!("{}:{}", self.look.map_or("own".into(), |l| l.to_string()), self.on.map(|o| if o { '1' } else { '0' }).iter().collect::<String>())
    }

    pub fn from_words(words: &str) -> Option<Job> {
        let (look, bits) = words.split_once(':')?;
        let look = if look == "own" { None } else { Some(look.parse::<usize>().ok().filter(|l| *l < LOOKS.len())?) };
        let bits: Vec<bool> = bits.chars().map(|c| match c { '1' => Some(true), '0' => Some(false), _ => None }).collect::<Option<_>>()?;
        Some(Job { look, on: bits.try_into().ok()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_lasts_until_a_theme_is_changed() {
        let mut now: Vec<Now> = PIECES.iter().map(|p| Now { installed: true, on: true, value: p.setting(1).map(|s| s.1.into()) }).collect();
        assert!(still(1, &now) && !still(2, &now));
        now[2].value = Some("Matter".into());
        assert!(!still(1, &now), "a theme of their own isn't one of ours");
        now[2].on = false;
        assert!(still(1, &now), "a piece that is off doesn't count");
    }

    #[test]
    fn light_mode_goes_without_see_through_windows() {
        assert_eq!(PIECES[DARK_ONLY].id, "translucent-windows");
        let mut on = [true; PIECES.len()];
        assert!(!fit(&mut on, false) && on[DARK_ONLY]);
        assert!(fit(&mut on, true) && on.iter().filter(|o| !**o).count() == 1 && !on[DARK_ONLY]);
        assert!(!fit(&mut on, true), "nothing left to change");
    }

    #[test]
    fn a_theme_of_their_own_is_told_from_ours() {
        assert!(PIECES[0].is_ours(Some("LiquidGlass2")));
        assert!(!PIECES[0].is_ours(Some("WinXP")) && !PIECES[0].is_ours(None));
        assert!(PIECES[5].is_ours(None), "a mod without a setting has nothing to keep");
    }

    #[test]
    fn jobs_survive_the_trip_and_nothing_else_is_accepted() {
        for job in [Job { look: Some(2), on: [true, false, true, true, false, false, true] }, Job { look: None, on: [false; 7] }] {
            assert_eq!(Job::from_words(&job.words()), Some(job));
        }
        for bad in ["", "9:1111111", "1:111", "1:11111112", "1:11111x1", "own", "own;x:1111111"] {
            assert_eq!(Job::from_words(bad), None, "{bad}");
        }
    }
}
