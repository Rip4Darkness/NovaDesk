//! To-dos, and reminders written the way people type them: "call Mum at 8 PM", "stretch in 20 minutes".
use chrono::{Days, NaiveDateTime, NaiveTime, TimeDelta, Timelike};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub text: String,
    #[serde(default)]
    pub due: Option<NaiveDateTime>,
    #[serde(default)]
    pub done: bool,
}

impl Item {
    pub fn read(text: &str, now: NaiveDateTime) -> Option<Item> {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            return None;
        }
        let (text, due) = split(&text, now).unwrap_or((text, None));
        Some(Item { text, due, done: false })
    }

    /// "8:00 PM" today, "Fri 8:00 PM" on another day.
    pub fn when(&self, now: NaiveDateTime) -> String {
        match self.due {
            Some(due) if due.date() == now.date() => clock(due),
            Some(due) => format!("{} {}", due.format("%a"), clock(due)),
            None => String::new(),
        }
    }
}

impl Item {
    /// The to-do the way a person would type it, for changing it.
    pub fn words(&self, now: NaiveDateTime) -> String {
        let day = match self.due.map(|d| (d.date() - now.date()).num_days()) {
            Some(0) => "",
            Some(1) => " tomorrow",
            _ => return self.text.clone(),
        };
        format!("{}{day} at {}", self.text, self.due.map(clock).unwrap_or_default())
    }

    /// The same to-do with new words. A time that the words couldn't show is kept.
    pub fn rewritten(&self, text: &str, now: NaiveDateTime) -> Option<Item> {
        let shown = self.words(now) != self.text;
        let new = Item::read(text, now)?;
        Some(Item { due: if shown { new.due } else { new.due.or(self.due) }, done: self.done, ..new })
    }
}

pub fn clock(at: NaiveDateTime) -> String {
    at.format("%-I:%M %p").to_string()
}

/// The first open reminder whose time has come.
pub fn due(items: &[Item], now: NaiveDateTime) -> Option<usize> {
    items.iter().position(|i| !i.done && i.due.is_some_and(|d| d <= now))
}

fn split(text: &str, now: NaiveDateTime) -> Option<(String, Option<NaiveDateTime>)> {
    let words: Vec<&str> = text.split(' ').collect();
    let small: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    let tomorrow = small.iter().position(|w| w == "tomorrow");
    let rest = |cut: &[usize]| {
        let kept: Vec<&str> = words.iter().enumerate().filter(|(i, _)| !cut.contains(i)).map(|(_, w)| *w).collect();
        (!kept.is_empty()).then(|| kept.join(" "))
    };
    for i in (0..words.len()).rev() {
        if small[i] == "in" && i + 2 < words.len() {
            let unit = match small[i + 2].trim_end_matches('s') {
                "minute" | "min" | "m" => 60,
                "hour" | "hr" | "h" => 3600,
                "day" | "d" => 86400,
                _ => continue,
            };
            let count: i64 = match small[i + 1].as_str() { "a" | "an" => 1, n => n.parse().ok().filter(|n| (1..=1000).contains(n))? };
            return Some((rest(&[i, i + 1, i + 2])?, Some(now + TimeDelta::seconds(unit * count))));
        }
        if small[i] == "at" && i + 1 < words.len() {
            let half = small.get(i + 2).filter(|w| matches!(w.trim_matches('.'), "am" | "pm" | "a.m" | "p.m"));
            let Some((time, sure)) = time_of_day(&small[i + 1], half.map(|h| h.starts_with('p'))) else { continue };
            let mut cut = vec![i, i + 1];
            cut.extend(half.map(|_| i + 2));
            cut.extend(tomorrow);
            let mut due = now.date().and_time(time);
            if tomorrow.is_some() {
                due = due.checked_add_days(Days::new(1))?;
            } else {
                // "at 8" means whichever 8 o'clock comes next.
                let step = if sure { 24 } else { 12 };
                while due <= now {
                    due += TimeDelta::hours(step);
                }
            }
            return Some((rest(&cut)?, Some(due)));
        }
    }
    None
}

/// The time, and whether it is certain which half of the day was meant.
fn time_of_day(word: &str, pm: Option<bool>) -> Option<(NaiveTime, bool)> {
    let (digits, pm) = match (word.strip_suffix("pm"), word.strip_suffix("am")) {
        (Some(d), _) => (d, Some(true)),
        (_, Some(d)) => (d, Some(false)),
        _ => (word, pm),
    };
    let (hour, minute) = digits.split_once(':').unwrap_or((digits, "0"));
    let (hour, minute): (u32, u32) = (hour.parse().ok()?, minute.parse().ok()?);
    let hour = match pm {
        Some(_) if !(1..=12).contains(&hour) => return None,
        Some(pm) => hour % 12 + if pm { 12 } else { 0 },
        None => hour,
    };
    let time = NaiveTime::from_hms_opt(hour, minute, 0)?;
    Some((time, pm.is_some() || time.hour() >= 12 || time.hour() == 0))
}

/// How long ago something was, in a word or two.
pub fn ago(since: std::time::Duration) -> String {
    match since.as_secs() / 60 {
        0 => "Now".into(),
        m if m < 60 => format!("{m} min"),
        m => format!("{} hr", m / 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ages_are_short() {
        let ago = |s| ago(std::time::Duration::from_secs(s));
        assert_eq!([ago(59), ago(60), ago(3599), ago(7300)], ["Now", "1 min", "59 min", "2 hr"]);
    }
    use chrono::NaiveDate;

    fn at(day: u32, hour: u32, minute: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2027, 3, day).unwrap().and_hms_opt(hour, minute, 0).unwrap()
    }

    #[track_caller]
    fn reads(text: &str, left: &str, due: Option<NaiveDateTime>) {
        let item = Item::read(text, at(1, 15, 0)).unwrap();
        assert_eq!((item.text.as_str(), item.due), (left, due));
    }

    #[test]
    fn understands_times() {
        reads("call Mum at 8 PM", "call Mum", Some(at(1, 20, 0)));
        reads("call Mum at 8:30pm", "call Mum", Some(at(1, 20, 30)));
        reads("at 8 pm call Mum", "call Mum", Some(at(1, 20, 0)));
        reads("call Mum at 8", "call Mum", Some(at(1, 20, 0)));
        reads("lunch at 12", "lunch", Some(at(2, 12, 0)));
        reads("bins at 9 am", "bins", Some(at(2, 9, 0)));
        reads("bins tomorrow at 9", "bins", Some(at(2, 9, 0)));
        reads("train at 18:05", "train", Some(at(1, 18, 5)));
        reads("train at 14:05", "train", Some(at(2, 14, 5)));
    }

    #[test]
    fn understands_waits() {
        reads("stretch in 20 minutes", "stretch", Some(at(1, 15, 20)));
        reads("check oven in an hour", "check oven", Some(at(1, 16, 0)));
    }

    #[test]
    fn leaves_plain_text_alone() {
        reads("buy milk", "buy milk", None);
        reads("look at photos", "look at photos", None);
        reads("meet at 25:99", "meet at 25:99", None);
        reads("put 3 in the box", "put 3 in the box", None);
        reads("at 8 PM", "at 8 PM", None);
        assert_eq!(Item::read("   ", at(1, 15, 0)), None);
    }

    #[test]
    fn finds_what_is_due() {
        let mut items = vec![Item::read("a", at(1, 9, 0)).unwrap(), Item::read("b in 5 minutes", at(1, 9, 0)).unwrap()];
        assert_eq!(due(&items, at(1, 9, 4)), None);
        assert_eq!(due(&items, at(1, 9, 5)), Some(1));
        items[1].done = true;
        assert_eq!(due(&items, at(1, 9, 5)), None);
    }

    #[test]
    fn a_to_do_can_be_rewritten() {
        let now = NaiveDateTime::parse_from_str("2026-12-31 15:00", "%Y-%m-%d %H:%M").unwrap();
        for typed in ["call Mum at 8 PM", "call Mum tomorrow at 8 PM", "call Mum"] {
            let item = Item::read(typed, now).unwrap();
            assert_eq!(item.rewritten(&item.words(now), now), Some(item.clone()), "{typed}");
        }
        let item = Item::read("call Mum at 8 PM", now).unwrap();
        assert_eq!(item.rewritten("call Dad", now).unwrap().due, None);
        assert_eq!(item.rewritten("  ", now), None);
        let far = Item { due: now.checked_add_days(Days::new(5)), ..item };
        assert_eq!(far.rewritten("call Dad", now).unwrap().due, far.due);
    }
}
