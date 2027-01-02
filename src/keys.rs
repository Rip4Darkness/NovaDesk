//! Keyboard shortcuts as text, such as "Ctrl + Alt + M".

/// Id, what it does, and the keys it starts with.
pub const ALL: [(&str, &str, &str); 7] = [
    ("open", "Open or close the notch", "Alt + N"),
    ("restart", "Restart Nova Desk", "Ctrl + R"),
    ("mute", "Mute", "Alt + Shift + M"),
    ("answer", "Answer a call", "Alt + Shift + A"),
    ("decline", "Decline a call", "Alt + Shift + D"),
    ("clip", "Save a clip", "Alt + Shift + C"),
    ("record", "Record the screen, or stop recording", "Alt + Shift + R"),
];

/// Windows' own numbers for the modifier keys.
const MODS: [(&str, u32); 3] = [("Ctrl", 2), ("Alt", 1), ("Shift", 4)];

/// Name, the character the interface reports it as, and Windows' number for it.
const NAMED: [(&str, char, u32); 15] = [
    ("Backspace", '\u{8}', 0x08), ("Tab", '\t', 0x09), ("Enter", '\n', 0x0d), ("Esc", '\u{1b}', 0x1b), ("Space", ' ', 0x20),
    ("PgUp", '\u{f72c}', 0x21), ("PgDown", '\u{f72d}', 0x22), ("End", '\u{f72b}', 0x23), ("Home", '\u{f729}', 0x24),
    ("Left", '\u{f702}', 0x25), ("Up", '\u{f700}', 0x26), ("Right", '\u{f703}', 0x27), ("Down", '\u{f701}', 0x28),
    ("Ins", '\u{f727}', 0x2d), ("Del", '\u{7f}', 0x2e),
];

/// Shortcuts people use all day inside other apps.
const RESERVED: [&str; 7] = ["Ctrl + A", "Ctrl + C", "Ctrl + V", "Ctrl + X", "Ctrl + Z", "Ctrl + Y", "Alt + F4"];

/// The shortcut for a key press, or why it can't be one.
pub fn read(key: &str, ctrl: bool, alt: bool, shift: bool) -> Result<String, &'static str> {
    const WHY: &str = "Use Ctrl, Alt or Shift with another key. Common editing shortcuts are reserved.";
    let name = name_of(key).ok_or(WHY)?;
    let mut parts: Vec<&str> = MODS.iter().zip([ctrl, alt, shift]).filter(|(_, on)| *on).map(|((n, _), _)| *n).collect();
    // Shift with a letter is just typing a capital.
    if parts.is_empty() || (parts == ["Shift"] && name.len() == 1) {
        return Err(WHY);
    }
    parts.push(&name);
    let keys = parts.join(" + ");
    if RESERVED.contains(&keys.as_str()) { Err(WHY) } else { Ok(keys) }
}

fn name_of(key: &str) -> Option<String> {
    let c = key.chars().next()?;
    if let Some(named) = NAMED.iter().find(|n| n.1 == c) {
        return Some(named.0.into());
    }
    match c {
        '\u{f704}'..='\u{f70f}' => Some(format!("F{}", c as u32 - 0xf703)),
        c if c.is_ascii_alphanumeric() => Some(c.to_ascii_uppercase().to_string()),
        _ => None,
    }
}

/// Modifier bits and the virtual key for RegisterHotKey.
pub fn codes(keys: &str) -> Option<(u32, u32)> {
    let mut mods = 0;
    let mut key = None;
    for part in keys.split(" + ") {
        if let Some((_, bit)) = MODS.iter().find(|(n, _)| *n == part) {
            mods |= bit;
        } else if let Some(named) = NAMED.iter().find(|n| n.0 == part) {
            key = Some(named.2);
        } else if let Some(n) = part.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=12).contains(n)) {
            key = Some(0x6f + n);
        } else if part.len() == 1 && part.as_bytes()[0].is_ascii_alphanumeric() {
            key = Some(part.as_bytes()[0].to_ascii_uppercase() as u32);
        }
    }
    (mods != 0).then_some((mods, key?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_what_was_pressed() {
        assert_eq!(read("m", true, true, false).unwrap(), "Ctrl + Alt + M");
        assert_eq!(read("\u{f708}", false, false, true).unwrap(), "Shift + F5");
        assert_eq!(read("\u{1b}", false, true, true).unwrap(), "Alt + Shift + Esc");
        for (key, ctrl, shift) in [("m", false, false), ("m", false, true), ("c", true, false), ("~", true, false)] {
            assert!(read(key, ctrl, false, shift).is_err(), "{key}");
        }
    }

    #[test]
    fn turns_names_into_codes() {
        assert_eq!(codes("Ctrl + Alt + M"), Some((3, 0x4d)));
        assert_eq!(codes("Ctrl + F5"), Some((2, 0x74)));
        assert_eq!(codes("F5"), None);
        for (id, _, usual) in ALL {
            assert!(codes(usual).is_some(), "{id}");
        }
        assert_eq!(codes("Alt + Space"), Some((1, 0x20)));
        assert_eq!(codes("Not set"), None);
    }
}
