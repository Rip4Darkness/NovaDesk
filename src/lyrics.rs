//! Lyrics that follow the song: reads the timed text and works out how far into the line the singer is.
use serde::Deserialize;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub at: Duration,
    pub text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    #[serde(default)]
    duration: f64,
    synced_lyrics: Option<String>,
}

/// Reads "[01:02.50] words" lines. One line can carry several times.
pub fn read(text: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    for row in text.lines() {
        let (mut rest, mut times) = (row.trim(), Vec::new());
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some(at) = tag.split_once(':').and_then(|(m, s)| Some(m.parse::<u32>().ok()? as f64 * 60.0 + s.parse::<f64>().ok().filter(|s| (0.0..60.0).contains(s))?)) else { break };
            times.push(Duration::from_secs_f64(at));
            rest = after.trim_start();
        }
        lines.extend(times.into_iter().map(|at| Line { at, text: rest.to_string() }));
    }
    lines.sort_by_key(|l| l.at);
    lines
}

/// The timed lyrics in the answer for one song, or in a list of search results if one is about as long as the song.
pub fn pick(answer: &str, length: Duration) -> Option<Vec<Line>> {
    let found: Vec<Record> = if answer.trim_start().starts_with('[') { serde_json::from_str(answer).ok()? } else { vec![serde_json::from_str(answer).ok()?] };
    found.into_iter().filter(|r| length.is_zero() || (r.duration - length.as_secs_f64()).abs() <= 3.0)
        .find_map(|r| Some(read(&r.synced_lyrics?)).filter(|l| !l.is_empty()))
}

/// The line being sung, if one has started, and how much of it is over, from 0 to 1.
pub fn sung(lines: &[Line], now: Duration) -> Option<(usize, f32)> {
    let i = lines.partition_point(|l| l.at <= now).checked_sub(1)?;
    // A line before a long break is sung at a normal pace, not stretched over the break.
    let usual = Duration::from_millis(600 + 110 * lines[i].text.chars().count() as u64);
    let long = lines.get(i + 1).map_or(usual, |n| n.at.saturating_sub(lines[i].at).min(usual));
    Some((i, ((now - lines[i].at).as_secs_f32() / long.as_secs_f32().max(0.1)).min(1.0)))
}

/// A video's title and channel, as the song and artist they most likely are.
pub fn tidy(title: &str, artist: &str) -> (String, String) {
    const EXTRA: [&str; 8] = ["official", "video", "audio", "lyric", "visuali", "remaster", "feat", "ft."];
    let mut name = title.to_string();
    for (open, close) in [('(', ')'), ('[', ']')] {
        let mut from = 0;
        while let Some(a) = name[from..].find(open).map(|a| a + from) {
            let Some(b) = name[a..].find(close).map(|b| b + a) else { break };
            let inside = name[a..b].to_lowercase();
            if EXTRA.iter().any(|e| inside.contains(e)) { name.replace_range(a..=b, "") } else { from = b + 1 }
        }
    }
    let mut artist = artist.trim_end_matches(" - Topic").trim_end_matches("VEVO").trim().to_string();
    if let Some((a, song)) = name.clone().split_once(" - ") {
        let same = |t: &str| t.to_lowercase().replace(' ', "");
        if same(a) == same(&artist) {
            (artist, name) = (a.trim().into(), song.into());
        }
    }
    (name.split_whitespace().collect::<Vec<_>>().join(" "), artist)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: &str = "[ar:Somebody]\n[00:10.00] One two three\n[00:12.50]\n[00:20.00][00:40.00] Again\nno time";

    #[test]
    fn timed_lines_are_read_in_order() {
        let lines = read(WORDS);
        assert_eq!(lines.iter().map(|l| (l.at.as_millis(), l.text.as_str())).collect::<Vec<_>>(), [(10000, "One two three"), (12500, ""), (20000, "Again"), (40000, "Again")]);
        assert!(read("just words\n[xx:yy] no").is_empty());
    }

    #[test]
    fn the_line_moves_with_the_song() {
        let (lines, at) = (read(WORDS), Duration::from_millis);
        assert_eq!(sung(&lines, at(9999)), None);
        assert_eq!(sung(&lines, at(10000)), Some((0, 0.0)));
        let (i, part) = sung(&lines, at(11000)).unwrap();
        assert!(i == 0 && part > 0.4 && part < 0.6, "{part}");
        assert_eq!(sung(&lines, at(25000)), Some((2, 1.0)), "done long before the next line");
        assert_eq!(sung(&lines, at(900_000)), Some((3, 1.0)));
    }

    #[test]
    fn only_a_song_of_the_same_length_will_do() {
        let list = r#"[{"duration":300,"syncedLyrics":"[00:01.00] Live"},{"duration":181.0,"syncedLyrics":null},{"duration":181.5,"syncedLyrics":"[00:02.00] Yes"}]"#;
        assert_eq!(pick(list, Duration::from_secs(180)).unwrap()[0].text, "Yes");
        assert_eq!(pick(r#"{"duration":180,"syncedLyrics":null}"#, Duration::from_secs(180)), None);
        assert_eq!(pick("<html>", Duration::ZERO), None);
    }

    #[test]
    fn video_titles_become_songs() {
        let t = |a, b| { let (x, y) = tidy(a, b); format!("{x}|{y}") };
        assert_eq!(t("The Band - Some Song (Official Video) [4K Remaster]", "TheBandVEVO"), "Some Song|The Band");
        assert_eq!(t("Some Song (Part 2)", "The Band - Topic"), "Some Song (Part 2)|The Band");
        assert_eq!(t("Öl (feat. Ä) - Ü", "X"), "Öl - Ü|X");
    }
}
