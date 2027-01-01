//! Small things that happen on the PC and show in the resting notch for a moment, such as the volume changing.

/// Id, name and what it shows, in the order they are listed.
pub const ALL: [(&str, &str, &str); 7] = [
    ("volume", "Volume", "The new level when it changes"),
    ("sound", "Mute", "When the sound goes off or on"),
    ("mic", "Microphone", "When it is muted or unmuted"),
    ("caps", "Caps Lock", "When it turns on or off"),
    ("num", "Num Lock", "When it turns on or off"),
    ("head", "Headphones", "When they connect or disconnect"),
    ("power", "Charging", "When the charger goes in or out"),
];

#[derive(Clone, Debug, PartialEq)]
pub enum Seen {
    /// Out of 100.
    Volume(f32),
    Sound(bool),
    Mic(bool),
    Caps(bool),
    Num(bool),
    Head(String, bool),
    /// Plugged in, and how full the battery is out of 100.
    Power(bool, u8),
}

/// What the notch writes: a name on the left and the state on the right.
#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    pub name: String,
    pub state: String,
    pub on: bool,
    /// How full the bar or the battery is, from 0 to 1.
    pub part: f32,
}

impl Seen {
    pub fn id(&self) -> &'static str {
        match self {
            Seen::Volume(_) => "volume",
            Seen::Sound(_) => "sound",
            Seen::Mic(_) => "mic",
            Seen::Caps(_) => "caps",
            Seen::Num(_) => "num",
            Seen::Head(..) => "head",
            Seen::Power(..) => "power",
        }
    }

    pub fn words(&self) -> Words {
        let switch = |name: &str, on: bool| Words { name: name.into(), state: if on { "On" } else { "Off" }.into(), on, part: 0.0 };
        match self {
            Seen::Volume(level) => Words { name: "Volume".into(), state: format!("{level:.0}"), on: true, part: level / 100.0 },
            Seen::Sound(on) => switch("Sound", *on),
            Seen::Mic(on) => switch("Microphone", *on),
            Seen::Caps(on) => switch("Caps Lock", *on),
            Seen::Num(on) => switch("Num Lock", *on),
            Seen::Head(name, on) => Words { name: name.clone(), state: if *on { "Connected" } else { "Disconnected" }.into(), on: *on, part: 0.0 },
            Seen::Power(on, full) => Words { name: if *on { "Charging" } else { "On battery" }.into(), state: format!("{full}%"), on: *on, part: *full as f32 / 100.0 },
        }
    }

    /// Made-up, for the Preview button.
    pub fn sample(id: &str) -> Option<Seen> {
        Some(match id {
            "volume" => Seen::Volume(64.0),
            "sound" => Seen::Sound(false),
            "mic" => Seen::Mic(false),
            "caps" => Seen::Caps(true),
            "num" => Seen::Num(true),
            "head" => Seen::Head("Headphones".into(), true),
            "power" => Seen::Power(true, 84),
            _ => return None,
        })
    }
}

/// Windows calls a wired pair after its sound card and adds technical endings to wireless ones.
pub fn headphones(device: &str) -> String {
    // A second device of the same kind is numbered in front: "2- WH-1000XM4".
    let name = device.split_once("- ").filter(|(n, _)| n.parse::<u8>().is_ok()).map_or(device, |(_, rest)| rest);
    let name = [" Hands-Free AG Audio", " Hands-Free", " Stereo"].iter().fold(name, |n, end| n.strip_suffix(end).unwrap_or(n)).trim();
    let card = ["Realtek", "High Definition Audio", "USB Audio Device", "Sound Technology"].iter().any(|c| name.contains(c));
    if name.is_empty() || card { "Headphones".into() } else { name.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pill_has_a_sample_of_its_own_kind() {
        for (id, ..) in ALL {
            assert_eq!(Seen::sample(id).map(|s| s.id()), Some(id));
        }
    }

    #[test]
    fn headphones_get_a_name_people_know() {
        for (given, shown) in [("WH-1000XM4 Stereo", "WH-1000XM4"), ("2- WH-1000XM4 Hands-Free AG Audio", "WH-1000XM4"), ("Realtek(R) Audio", "Headphones"), ("", "Headphones"), ("Arctis - 7", "Arctis - 7")] {
            assert_eq!(headphones(given), shown);
        }
    }
}
