//! Turns readings into the graphs on the This PC page.
use std::collections::HashMap;

/// Half a minute at two readings a second.
pub const KEEP: usize = 60;

/// The graph's size in `Gauge` in notch.slint.
const SIZE: (f32, f32) = (289.0, 58.0);

/// The graph's top edge, and the same shape closed along the bottom for the fill.
/// Sized for a `SIZE` box, with the newest reading at the right edge.
pub fn graph(values: &[f32]) -> (String, String) {
    let first = KEEP.saturating_sub(values.len());
    let across = |i: usize| i as f32 * SIZE.0 / (KEEP - 1) as f32;
    let points: Vec<String> = values.iter().enumerate().map(|(i, v)| format!("{:.1} {:.1}", across(first + i), SIZE.1 - 1.0 - v.clamp(0.0, 100.0) / 100.0 * (SIZE.1 - 2.0))).collect();
    if points.len() < 2 {
        return Default::default();
    }
    let line = format!("M {}", points.join(" L "));
    let area = format!("{line} L {} {} L {:.1} {1} Z", SIZE.0, SIZE.1, across(first));
    (line, area)
}

/// How busy one graphics card is. Windows gives a number for each program on each part of the card, and
/// Task Manager shows the busiest part, so this adds up the programs and takes the highest.
pub fn busiest<'a>(readings: impl Iterator<Item = (&'a str, f64)>, card: &str) -> f64 {
    let mut parts: HashMap<&str, f64> = HashMap::new();
    for (name, value) in readings.filter(|(n, _)| is_card(n, card)) {
        if let Some((_, part)) = name.split_once("_phys_") {
            *parts.entry(part).or_default() += value;
        }
    }
    parts.into_values().fold(0.0, f64::max).min(100.0)
}

/// The first of these cards that Windows has readings for, or simply the first. Drivers for extra displays, such as
/// DisplayLink, can make Windows list a card a second time under another id, and that copy never has any.
pub fn counted(cards: &[String], readings: &[String]) -> usize {
    cards.iter().position(|c| readings.iter().any(|r| is_card(r, c))).unwrap_or(0)
}

/// Whether a reading belongs to this card. Windows isn't consistent about capitals in these names.
pub fn is_card(name: &str, card: &str) -> bool {
    name.to_ascii_lowercase().contains(&card.to_ascii_lowercase())
}

/// The processor's name without the parts that only take up room.
pub fn short_name(name: &str) -> String {
    let name = name.split(" @ ").next().unwrap_or("").replace("(R)", "").replace("(TM)", "").replace("(tm)", "");
    let words: Vec<&str> = name.split_whitespace().filter(|w| !matches!(*w, "CPU" | "Processor") && !w.ends_with("-Core")).collect();
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_reading_sits_at_the_right_edge() {
        assert_eq!(graph(&[10.0]), Default::default(), "one reading is not a line");
        let (line, area) = graph(&[0.0, 50.0, 140.0]);
        assert_eq!(line, "M 279.2 57.0 L 284.1 29.0 L 289.0 1.0");
        assert_eq!(area, "M 279.2 57.0 L 284.1 29.0 L 289.0 1.0 L 289 58 L 279.2 58 Z");
        assert!(graph(&[1.0; KEEP]).0.starts_with("M 0.0 56.4"));
    }

    #[test]
    fn a_card_is_as_busy_as_its_busiest_part() {
        let all = [
            ("pid_1_luid_0x00000000_0x0000D3F4_phys_0_eng_0_engtype_3D", 30.0),
            ("pid_2_luid_0x00000000_0x0000D3F4_phys_0_eng_0_engtype_3D", 15.0),
            ("pid_2_luid_0x00000000_0x0000d3f4_phys_0_eng_5_engtype_VideoDecode", 40.0),
            ("pid_3_luid_0x00000000_0x0000AAAA_phys_0_eng_0_engtype_3D", 99.0),
        ];
        assert_eq!(busiest(all.into_iter(), "luid_0x00000000_0x0000D3F4"), 45.0);
        assert_eq!(busiest(all.into_iter(), "luid_0x00000000_0x00000001"), 0.0);
    }

    #[test]
    fn a_copy_of_a_card_is_passed_over() {
        let cards = ["luid_0x00000000_0xECF0436A_".to_string(), "luid_0x00000000_0x00016744_".into()];
        assert_eq!(counted(&cards, &["luid_0x00000000_0x00016744_phys_0".into()]), 1);
        assert_eq!(counted(&cards, &[]), 0);
    }

    #[test]
    fn processor_names_are_short() {
        assert_eq!(short_name("Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz"), "Intel Core i7-9700K");
        assert_eq!(short_name("AMD Ryzen 7 5800X 8-Core Processor             "), "AMD Ryzen 7 5800X");
    }
}
