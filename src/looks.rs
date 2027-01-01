//! The looks for Windows itself: which Windhawk mods each one needs and how they are set.
//! The mods run inside Windhawk. Nova Desk only changes their settings.

pub struct Piece {
    /// The mod's own id in Windhawk.
    pub id: &'static str,
    pub name: &'static str,
    pub what: &'static str,
    /// The setting that changes with the look, and its value for each of `LOOKS`. Empty: the mod is only switched on.
    key: &'static str,
    values: [&'static str; 4],
}

pub const LOOKS: [&str; 4] = ["Translucent", "Liquid Glass", "Mac Glass", "Tinted Glass"];

pub const PIECES: [Piece; 7] = [
    Piece {
        id: "windows-11-taskbar-styler", name: "Taskbar", what: "Restyles the bar and its buttons", key: "theme",
        values: ["TranslucentTaskbar", "LiquidGlass2", "OS26_Liquid_Glass_variant_ClearMacDock", "TintedGlass"],
    },
    Piece {
        id: "windows-11-start-menu-styler", name: "Start menu", what: "Restyles Start and search", key: "theme",
        values: ["TranslucentStartMenu", "LiquidGlass2", "OS26 Tahoe App Launcher_variant_ClearCenter", "TintedGlass"],
    },
    Piece {
        id: "windows-11-notification-center-styler", name: "Notifications", what: "Restyles alerts and quick settings", key: "theme",
        values: ["TranslucentShell", "LiquidGlass", "OS26 Tahoe Glass", "TintedGlass"],
    },
    Piece {
        id: "windows-11-file-explorer-styler", name: "File Explorer", what: "Restyles your folder windows", key: "theme",
        values: ["Translucent Explorer11", "LiquidGlass", "OS26 Liquid Glass", "TintedGlass"],
    },
    Piece {
        id: "translucent-windows", name: "See-through windows", what: "Blurs what is behind your apps", key: "BackgroundEffects.type",
        values: ["acrylicblur", "acrylicblur", "acrylicblur", "acrylicsystem"],
    },
    Piece { id: "taskbar-dock-animation", name: "Taskbar animation", what: "Icons grow under your mouse, like on a Mac", key: "", values: [""; 4] },
    Piece { id: "taskbar-icon-size", name: "Bigger taskbar icons", what: "A taller bar with larger, sharper icons", key: "", values: [""; 4] },
];

impl Piece {
    pub fn setting(&self, look: usize) -> Option<(&'static str, &'static str)> {
        (!self.key.is_empty()).then(|| (self.key, self.values[look.min(LOOKS.len() - 1)]))
    }

    pub fn key(&self) -> Option<&'static str> {
        (!self.key.is_empty()).then_some(self.key)
    }
}

/// A mod as Windhawk has it now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub installed: bool,
    pub on: bool,
    pub value: Option<String>,
}

/// The look Windows has now, if the styled pieces that are on agree on one.
pub fn current(now: &[Now]) -> Option<usize> {
    let styled = || PIECES.iter().zip(now).take(4).filter(|(_, n)| n.on);
    (0..LOOKS.len()).find(|l| styled().next().is_some() && styled().all(|(p, n)| n.value.as_deref() == Some(p.values[*l])))
}

/// What to do, as it is handed to the copy of Nova Desk that runs as administrator. That copy only accepts these words.
#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Apply { look: Option<usize>, on: [bool; PIECES.len()] },
    PutBack,
}

impl Job {
    pub fn words(&self) -> String {
        match self {
            Job::PutBack => "back".into(),
            Job::Apply { look, on } => format!("{}:{}", look.map_or("-".into(), |l| l.to_string()), on.map(|o| if o { '1' } else { '0' }).iter().collect::<String>()),
        }
    }

    pub fn from_words(words: &str) -> Option<Job> {
        if words == "back" {
            return Some(Job::PutBack);
        }
        let (look, bits) = words.split_once(':')?;
        let look = if look == "-" { None } else { Some(look.parse::<usize>().ok().filter(|l| *l < LOOKS.len())?) };
        let bits: Vec<bool> = bits.chars().map(|c| match c { '1' => Some(true), '0' => Some(false), _ => None }).collect::<Option<_>>()?;
        Some(Job::Apply { look, on: bits.try_into().ok()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_look_is_recognised_from_the_mods() {
        let mut now: Vec<Now> = PIECES.iter().map(|p| Now { installed: true, on: true, value: p.setting(1).map(|s| s.1.into()) }).collect();
        assert_eq!(current(&now), Some(1));
        now[2].value = Some("Matter".into());
        assert_eq!(current(&now), None, "a theme of their own isn't one of ours");
        now[2].on = false;
        assert_eq!(current(&now), Some(1), "a piece that is off doesn't count");
        now.iter_mut().for_each(|n| n.on = false);
        assert_eq!(current(&now), None);
    }

    #[test]
    fn jobs_survive_the_trip_and_nothing_else_is_accepted() {
        for job in [Job::PutBack, Job::Apply { look: Some(2), on: [true, false, true, true, false, false, true] }, Job::Apply { look: None, on: [false; 7] }] {
            assert_eq!(Job::from_words(&job.words()), Some(job));
        }
        for bad in ["", "9:1111111", "1:111", "1:11111112", "1:11111x1", "back;x"] {
            assert_eq!(Job::from_words(bad), None, "{bad}");
        }
    }
}
