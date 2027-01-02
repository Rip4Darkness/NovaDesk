//! The clock page's time zones. Daylight saving comes from the tz database that is built in.
use chrono::{DateTime, Offset, TimeZone, Timelike, Utc};
use chrono_tz::{TZ_VARIANTS, Tz};
use serde::{Deserialize, Serialize};

/// A place the person picked. The name is kept apart, because most cities share a zone with a larger one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub name: String,
    pub zone: String,
}

/// More would not fit any screen.
pub const MOST: usize = 12;

/// Well-known places, their country and other words people type for them, and their zone. Everything else comes from the database's own names.
const PLACES: &[(&str, &str, &str)] = &[
    ("New York", "United States, Eastern Time, EST, EDT, ET, USA", "America/New_York"),
    ("Los Angeles", "United States, Pacific Time, PST, PDT, PT, California, USA", "America/Los_Angeles"),
    ("Chicago", "United States, Central Time, CST, CDT, CT, USA", "America/Chicago"),
    ("Denver", "United States, Mountain Time, MST, MDT, MT, USA", "America/Denver"),
    ("San Francisco", "United States, California, USA", "America/Los_Angeles"),
    ("Seattle", "United States, USA", "America/Los_Angeles"),
    ("San Diego", "United States, California, USA", "America/Los_Angeles"),
    ("Las Vegas", "United States, Nevada, USA", "America/Los_Angeles"),
    ("Portland", "United States, Oregon, USA", "America/Los_Angeles"),
    ("Phoenix", "United States, Arizona, USA", "America/Phoenix"),
    ("Dallas", "United States, Texas, USA", "America/Chicago"),
    ("Houston", "United States, Texas, USA", "America/Chicago"),
    ("Austin", "United States, Texas, USA", "America/Chicago"),
    ("Minneapolis", "United States, USA", "America/Chicago"),
    ("New Orleans", "United States, USA", "America/Chicago"),
    ("Boston", "United States, USA", "America/New_York"),
    ("Washington", "United States, DC, USA", "America/New_York"),
    ("Philadelphia", "United States, USA", "America/New_York"),
    ("Atlanta", "United States, Georgia, USA", "America/New_York"),
    ("Miami", "United States, Florida, USA", "America/New_York"),
    ("Detroit", "United States, USA", "America/Detroit"),
    ("Anchorage", "United States, Alaska, USA", "America/Anchorage"),
    ("Honolulu", "United States, Hawaii, HST, USA", "Pacific/Honolulu"),
    ("Toronto", "Canada, Ontario", "America/Toronto"),
    ("Ottawa", "Canada, Ontario", "America/Toronto"),
    ("Montreal", "Canada, Quebec", "America/Toronto"),
    ("Vancouver", "Canada, British Columbia", "America/Vancouver"),
    ("Calgary", "Canada, Alberta", "America/Edmonton"),
    ("Edmonton", "Canada, Alberta", "America/Edmonton"),
    ("Winnipeg", "Canada, Manitoba", "America/Winnipeg"),
    ("Halifax", "Canada, Atlantic Time", "America/Halifax"),
    ("St. John's", "Canada, Newfoundland", "America/St_Johns"),
    ("Mexico City", "Mexico", "America/Mexico_City"),
    ("Sao Paulo", "Brazil", "America/Sao_Paulo"),
    ("Rio de Janeiro", "Brazil", "America/Sao_Paulo"),
    ("Buenos Aires", "Argentina", "America/Argentina/Buenos_Aires"),
    ("Bogota", "Colombia", "America/Bogota"),
    ("Lima", "Peru", "America/Lima"),
    ("Santiago", "Chile", "America/Santiago"),
    ("London", "United Kingdom, England, GMT, BST, UK", "Europe/London"),
    ("Manchester", "United Kingdom, England, UK", "Europe/London"),
    ("Edinburgh", "United Kingdom, Scotland, UK", "Europe/London"),
    ("Dublin", "Ireland", "Europe/Dublin"),
    ("Lisbon", "Portugal", "Europe/Lisbon"),
    ("Paris", "France, CET, CEST", "Europe/Paris"),
    ("Berlin", "Germany, CET, CEST", "Europe/Berlin"),
    ("Munich", "Germany", "Europe/Berlin"),
    ("Hamburg", "Germany", "Europe/Berlin"),
    ("Frankfurt", "Germany", "Europe/Berlin"),
    ("Madrid", "Spain", "Europe/Madrid"),
    ("Barcelona", "Spain", "Europe/Madrid"),
    ("Rome", "Italy", "Europe/Rome"),
    ("Milan", "Italy", "Europe/Rome"),
    ("Amsterdam", "Netherlands", "Europe/Amsterdam"),
    ("Brussels", "Belgium", "Europe/Brussels"),
    ("Zurich", "Switzerland", "Europe/Zurich"),
    ("Geneva", "Switzerland", "Europe/Zurich"),
    ("Vienna", "Austria", "Europe/Vienna"),
    ("Prague", "Czechia", "Europe/Prague"),
    ("Warsaw", "Poland", "Europe/Warsaw"),
    ("Budapest", "Hungary", "Europe/Budapest"),
    ("Stockholm", "Sweden", "Europe/Stockholm"),
    ("Oslo", "Norway", "Europe/Oslo"),
    ("Copenhagen", "Denmark", "Europe/Copenhagen"),
    ("Helsinki", "Finland", "Europe/Helsinki"),
    ("Athens", "Greece", "Europe/Athens"),
    ("Bucharest", "Romania", "Europe/Bucharest"),
    ("Kyiv", "Ukraine, Kiev", "Europe/Kyiv"),
    ("Istanbul", "Turkey", "Europe/Istanbul"),
    ("Moscow", "Russia", "Europe/Moscow"),
    ("Cairo", "Egypt", "Africa/Cairo"),
    ("Alexandria", "Egypt", "Africa/Cairo"),
    ("Casablanca", "Morocco", "Africa/Casablanca"),
    ("Algiers", "Algeria", "Africa/Algiers"),
    ("Tunis", "Tunisia", "Africa/Tunis"),
    ("Khartoum", "Sudan", "Africa/Khartoum"),
    ("Lagos", "Nigeria", "Africa/Lagos"),
    ("Nairobi", "Kenya", "Africa/Nairobi"),
    ("Johannesburg", "South Africa", "Africa/Johannesburg"),
    ("Cape Town", "South Africa", "Africa/Johannesburg"),
    ("Dubai", "United Arab Emirates, UAE", "Asia/Dubai"),
    ("Abu Dhabi", "United Arab Emirates, UAE", "Asia/Dubai"),
    ("Riyadh", "Saudi Arabia, KSA", "Asia/Riyadh"),
    ("Jeddah", "Saudi Arabia, KSA", "Asia/Riyadh"),
    ("Mecca", "Saudi Arabia, Makkah, KSA", "Asia/Riyadh"),
    ("Doha", "Qatar", "Asia/Qatar"),
    ("Kuwait City", "Kuwait", "Asia/Kuwait"),
    ("Amman", "Jordan", "Asia/Amman"),
    ("Beirut", "Lebanon", "Asia/Beirut"),
    ("Damascus", "Syria", "Asia/Damascus"),
    ("Baghdad", "Iraq", "Asia/Baghdad"),
    ("Jerusalem", "Al-Quds", "Asia/Jerusalem"),
    ("Gaza", "Palestine", "Asia/Gaza"),
    ("Tehran", "Iran", "Asia/Tehran"),
    ("Karachi", "Pakistan", "Asia/Karachi"),
    ("Lahore", "Pakistan", "Asia/Karachi"),
    ("Islamabad", "Pakistan", "Asia/Karachi"),
    ("Mumbai", "India, IST", "Asia/Kolkata"),
    ("New Delhi", "India, IST", "Asia/Kolkata"),
    ("Bangalore", "India, Bengaluru, IST", "Asia/Kolkata"),
    ("Kolkata", "India, IST", "Asia/Kolkata"),
    ("Dhaka", "Bangladesh", "Asia/Dhaka"),
    ("Colombo", "Sri Lanka", "Asia/Colombo"),
    ("Kathmandu", "Nepal", "Asia/Kathmandu"),
    ("Bangkok", "Thailand", "Asia/Bangkok"),
    ("Hanoi", "Vietnam", "Asia/Bangkok"),
    ("Ho Chi Minh City", "Vietnam, Saigon", "Asia/Ho_Chi_Minh"),
    ("Jakarta", "Indonesia", "Asia/Jakarta"),
    ("Bali", "Indonesia", "Asia/Makassar"),
    ("Kuala Lumpur", "Malaysia", "Asia/Kuala_Lumpur"),
    ("Singapore", "Singapore", "Asia/Singapore"),
    ("Manila", "Philippines", "Asia/Manila"),
    ("Hong Kong", "Hong Kong", "Asia/Hong_Kong"),
    ("Taipei", "Taiwan", "Asia/Taipei"),
    ("Beijing", "China", "Asia/Shanghai"),
    ("Shanghai", "China", "Asia/Shanghai"),
    ("Shenzhen", "China", "Asia/Shanghai"),
    ("Seoul", "South Korea, KST", "Asia/Seoul"),
    ("Tokyo", "Japan, JST", "Asia/Tokyo"),
    ("Osaka", "Japan, JST", "Asia/Tokyo"),
    ("Sydney", "Australia, AEST, AEDT", "Australia/Sydney"),
    ("Melbourne", "Australia, AEST, AEDT", "Australia/Melbourne"),
    ("Brisbane", "Australia, Queensland", "Australia/Brisbane"),
    ("Perth", "Australia", "Australia/Perth"),
    ("Adelaide", "Australia", "Australia/Adelaide"),
    ("Canberra", "Australia", "Australia/Sydney"),
    ("Auckland", "New Zealand, NZST, NZDT", "Pacific/Auckland"),
    ("Wellington", "New Zealand", "Pacific/Auckland"),
    ("UTC", "Coordinated Universal Time, GMT, Zulu", "UTC"),
];

const REGIONS: [&str; 10] = ["Africa", "America", "Antarctica", "Arctic", "Asia", "Atlantic", "Australia", "Europe", "Indian", "Pacific"];

/// Places that match what was typed: name, country or region, and zone. Names that start with it come first.
pub fn search(typed: &str) -> Vec<(String, String, String)> {
    let typed = typed.trim().to_lowercase();
    if typed.is_empty() {
        return Vec::new();
    }
    let known = PLACES.iter().map(|(name, words, zone)| (name.to_string(), words.to_string(), zone.to_string()));
    let rest = TZ_VARIANTS.iter().filter_map(|tz| {
        let (region, name) = (tz.name().split('/').next()?, tz.name().rsplit('/').next()?.replace('_', " "));
        (REGIONS.contains(&region) && name != region && !PLACES.iter().any(|p| p.2 == tz.name() || p.0 == name)).then(|| (name, region.to_string(), tz.name().to_string()))
    });
    let rank = |name: &str, words: &str| {
        let (name, words) = (name.to_lowercase(), words.to_lowercase());
        match () {
            _ if name.starts_with(&typed) => Some(0),
            _ if words.split(", ").any(|w| w == typed) => Some(1),
            _ if name.split([' ', '-']).any(|w| w.starts_with(&typed)) => Some(2),
            _ if words.split(", ").any(|w| w.starts_with(&typed)) => Some(3),
            _ => None,
        }
    };
    let mut hits: Vec<_> = known.chain(rest).filter_map(|p| Some((rank(&p.0, &p.1)?, p))).collect();
    hits.sort_by_key(|h| h.0);
    hits.into_iter().map(|(_, (name, words, zone))| (name, words.split(", ").next().unwrap_or_default().to_string(), zone)).collect()
}

/// What a clock there shows now.
#[derive(Debug, PartialEq)]
pub struct Shown {
    pub time: String,
    /// "Tomorrow, 5 hours ahead"
    pub detail: String,
    /// Seconds since midnight, for the hands.
    pub seconds: f32,
    pub day: bool,
}

pub fn show<Here: TimeZone>(zone: &str, now: DateTime<Here>) -> Option<Shown> {
    let there = now.with_timezone(&zone.parse::<Tz>().ok()?);
    let ahead = (there.offset().fix().local_minus_utc() - now.offset().fix().local_minus_utc()) / 60;
    let day = match there.date_naive().signed_duration_since(now.date_naive()).num_days() {
        0 => "Today",
        d if d > 0 => "Tomorrow",
        _ => "Yesterday",
    };
    let (hours, minutes) = (ahead.abs() / 60, ahead.abs() % 60);
    let far = match (hours, minutes) {
        (0, 0) => "same time".into(),
        (0, m) => format!("{m} min"),
        (1, 0) => "1 hour".into(),
        (h, 0) => format!("{h} hours"),
        (h, m) => format!("{h} h {m} min"),
    };
    let side = if ahead > 0 { " ahead" } else if ahead < 0 { " behind" } else { "" };
    Some(Shown {
        time: crate::tasks::clock(there.naive_local()),
        detail: format!("{day}, {far}{side}"),
        seconds: there.num_seconds_from_midnight() as f32,
        day: (6..19).contains(&there.hour()),
    })
}

/// Drops what isn't a real zone, and anything there twice.
pub fn tidy(zones: Vec<Zone>) -> Vec<Zone> {
    let mut out: Vec<Zone> = Vec::new();
    for z in zones {
        if show(&z.zone, Utc::now()).is_some() && !out.contains(&z) && out.len() < MOST {
            out.push(z);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;

    fn at(text: &str) -> DateTime<FixedOffset> {
        DateTime::parse_from_rfc3339(text).unwrap()
    }

    #[test]
    fn every_place_has_a_real_zone() {
        for (name, _, zone) in PLACES {
            assert!(zone.parse::<Tz>().is_ok(), "{name}: {zone}");
        }
    }

    #[test]
    fn daylight_saving_is_followed() {
        // Toronto in winter and in summer. Dubai never changes its clocks.
        let winter = show("Asia/Dubai", at("2027-01-01T20:00:00-05:00")).unwrap();
        assert_eq!(winter, Shown { time: "5:00 AM".into(), detail: "Tomorrow, 9 hours ahead".into(), seconds: 18_000.0, day: false });
        assert_eq!(show("Asia/Dubai", at("2027-07-01T20:00:00-04:00")).unwrap().detail, "Tomorrow, 8 hours ahead");
        // The two weeks in March when New York has changed and London has not.
        assert_eq!(show("Europe/London", at("2027-03-20T12:00:00-04:00")).unwrap().detail, "Today, 4 hours ahead");
        assert_eq!(show("Europe/London", at("2027-04-20T12:00:00-04:00")).unwrap().detail, "Today, 5 hours ahead");
    }

    #[test]
    fn odd_offsets_and_earlier_days_read_well() {
        assert_eq!(show("Asia/Kathmandu", at("2027-01-01T12:00:00+05:30")).unwrap().detail, "Today, 15 min ahead");
        assert_eq!(show("Asia/Kolkata", at("2027-01-01T12:00:00-05:00")).unwrap().detail, "Today, 10 h 30 min ahead");
        assert_eq!(show("Pacific/Honolulu", at("2027-01-01T03:00:00-05:00")).unwrap().detail, "Yesterday, 5 hours behind");
        assert_eq!(show("America/Toronto", at("2027-01-01T03:00:00-05:00")).unwrap().detail, "Today, same time");
        assert_eq!(show("Nowhere/Land", at("2027-01-01T03:00:00-05:00")), None);
    }

    #[test]
    fn places_are_found_by_city_country_or_short_name() {
        let first = |typed: &str| search(typed).first().cloned().unwrap_or_default();
        assert_eq!(first("tok").0, "Tokyo");
        assert_eq!(first("japan"), ("Tokyo".into(), "Japan".into(), "Asia/Tokyo".into()));
        assert_eq!(first("pst").0, "Los Angeles");
        assert_eq!(first("york").0, "New York");
        assert_eq!(first("reykj").2, "Atlantic/Reykjavik");
        assert!(search("  ").is_empty() && search("qqqq").is_empty());
        assert!(search("egypt").iter().all(|p| p.2 == "Africa/Cairo"));
    }

    #[test]
    fn saved_zones_are_checked() {
        let z = |name: &str, zone: &str| Zone { name: name.into(), zone: zone.into() };
        assert_eq!(tidy(vec![z("Cairo", "Africa/Cairo"), z("Cairo", "Africa/Cairo"), z("Moon", "Moon/Base")]), vec![z("Cairo", "Africa/Cairo")]);
    }
}
