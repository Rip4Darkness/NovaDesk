//! Keyboard shortcuts as text, such as "Ctrl + Alt + M".

pub const ALL: [(&str, &str); 5] =
    [("open", "Open the notch"), ("mute", "Mute"), ("answer", "Answer a call"), ("decline", "Decline a call"), ("clip", "Save a clip")];

/// Windows' own numbers for the modifier keys.
const MODS: [(&str, u32); 3] = [("Ctrl", 2), ("Alt", 1), ("Shift", 4)];

/// The shortcut for a key press, or why it can't be one.
pub fn read(key: &str, ctrl: bool, alt: bool, shift: bool) -> Result<String, &'static str> {
    let name = name_of(key).ok_or("That key can't be used")?;
    if !(ctrl || alt) && !(name.starts_with('F') && name.len() > 1) {
        return Err("Add Ctrl or Alt, so it doesn't get in the way of typing");
    }
    let mut parts: Vec<&str> = MODS.iter().zip([ctrl, alt, shift]).filter(|(_, on)| *on).map(|((n, _), _)| *n).collect();
    parts.push(&name);
    Ok(parts.join(" + "))
}

fn name_of(key: &str) -> Option<String> {
    let c = key.chars().next()?;
    match c {
        '\u{f704}'..='\u{f70f}' => Some(format!("F{}", c as u32 - 0xf703)),
        ' ' => Some("Space".into()),
        c if c.is_ascii_alphanumeric() => Some(c.to_ascii_uppercase().to_string()),
        // With Ctrl held, some systems report the letter as a control code.
        '\u{1}'..='\u{1a}' if !matches!(c, '\u{8}' | '\t' | '\n' | '\r') => Some(((c as u8 + b'A' - 1) as char).to_string()),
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
        } else if part == "Space" {
            key = Some(0x20);
        } else if let Some(n) = part.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=12).contains(n)) {
            key = Some(0x6f + n);
        } else if part.len() == 1 && part.as_bytes()[0].is_ascii_alphanumeric() {
            key = Some(part.as_bytes()[0].to_ascii_uppercase() as u32);
        }
    }
    Some((mods, key?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_what_was_pressed() {
        assert_eq!(read("m", true, true, false).unwrap(), "Ctrl + Alt + M");
        assert_eq!(read("\u{f708}", false, false, false).unwrap(), "F5");
        assert!(read("m", false, false, true).is_err());
        assert!(read("\u{1b}", true, false, false).is_err());
    }

    #[test]
    fn turns_names_into_codes() {
        assert_eq!(codes("Ctrl + Alt + M"), Some((3, 0x4d)));
        assert_eq!(codes("F5"), Some((0, 0x74)));
        assert_eq!(codes("Alt + Space"), Some((1, 0x20)));
        assert_eq!(codes("Not set"), None);
    }
}
