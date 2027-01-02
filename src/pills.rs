//! Small things that happen on the PC and show in the resting notch for a moment, such as the volume changing.

/// Id, name and what it shows, in the order they are listed.
pub const ALL: [(&str, &str, &str); 7] = [
    ("volume", "Volume", "The new level when it changes"),
    ("sound", "Mute", "When the sound goes off or on"),
    ("mic", "Microphone", "When it is muted or unmuted"),
    ("caps", "Caps Lock", "When it turns on or off"),
    ("num", "Num Lock", "When it turns on or off"),
    ("device", "Devices", "When one connects or disconnects, with its battery"),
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
    Device(Device),
    /// Plugged in, and how full the battery is out of 100.
    Power(bool, u8),
}

/// Anything that connects or disconnects: a mouse, headphones, a phone, a USB stick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    /// The same number means that more is known about the one that is on show already. 0 is always a new one.
    pub turn: u32,
    pub name: String,
    /// Its icon: mouse, keys, head, pad, phone, mic, disk, speaker, camera, or plug for anything else.
    pub kind: &'static str,
    pub on: bool,
    /// Out of 100, if it says.
    pub level: Option<u8>,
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
            Seen::Device(_) => "device",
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
            // Without a level there is no ring to fill.
            Seen::Device(d) => Words { name: d.name.clone(), state: if d.on { "Connected" } else { "Disconnected" }.into(), on: d.on, part: d.level.map_or(-1.0, |l| l as f32 / 100.0) },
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
            "device" => Seen::Device(Device { name: "Wireless Mouse".into(), kind: "mouse", on: true, level: Some(76), ..Default::default() }),
            "power" => Seen::Power(true, 84),
            _ => return None,
        })
    }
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
}
