//! Which apps were opened last, from the list Windows keeps for its own Start menu.

/// Windows stores the names with every letter moved 13 places.
pub fn unscramble(name: &str) -> String {
    name.chars().map(|c| match c {
        'a'..='z' => ((c as u8 - b'a' + 13) % 26 + b'a') as char,
        'A'..='Z' => ((c as u8 - b'A' + 13) % 26 + b'A') as char,
        _ => c,
    }).collect()
}

/// When the app was last opened, as Windows counts time. None for one that never was.
pub fn last_opened(entry: &[u8]) -> Option<u64> {
    let time = u64::from_le_bytes(entry.get(60..68)?.try_into().ok()?);
    (time != 0).then_some(time)
}

/// The ids in `known` that were opened, latest first. `opened` may name the same app in other capitals.
pub fn latest<'a>(known: impl Iterator<Item = &'a str>, opened: &[(String, u64)]) -> Vec<String> {
    let mut found: Vec<(u64, &str)> = known.filter_map(|id| {
        opened.iter().filter(|(name, _)| name.eq_ignore_ascii_case(id)).map(|(_, t)| *t).max().map(|t| (t, id))
    }).collect();
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    found.into_iter().map(|f| f.1.into()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_windows_own_list() {
        assert_eq!(unscramble("{6Q809377-6NS0}\\Abgrcnq.rkr"), "{6D809377-6AF0}\\Notepad.exe");
        let mut entry = vec![0u8; 72];
        assert_eq!(last_opened(&entry), None);
        entry[60] = 5;
        assert_eq!(last_opened(&entry), Some(5));
        assert_eq!(last_opened(&entry[..16]), None);
    }

    #[test]
    fn the_latest_app_comes_first() {
        let opened = [("chrome".to_string(), 3), ("Gone".into(), 9), ("Notes!App".into(), 7)];
        assert_eq!(latest(["Chrome", "Never", "Notes!App"].into_iter(), &opened), ["Notes!App", "Chrome"]);
    }
}
