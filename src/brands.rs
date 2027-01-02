//! How each maker's wireless devices say how full they are, apart from Bluetooth ones and Logitech's (see `win/battery.rs`).
//! Every message here is a question that changes nothing on the device. A device is only asked when it is in the list, in
//! the place the list names, because the same bytes can mean something else to another maker's device.
//! Where the messages were learned is in `THIRD_PARTY_NOTICES.md`.

/// A place on a device that can be spoken to. Windows calls it a HID collection. A device has several.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spot {
    pub maker: u16,
    pub model: u16,
    /// The number of the USB interface it is on.
    pub side: Option<u8>,
    pub page: u16,
    pub usage: u16,
    /// How long its messages are, with the first byte, which is the message's number, or 0 where a device doesn't number them.
    pub hears: u16,
    pub says: u16,
    pub feature: u16,
    /// What the device calls itself.
    pub name: String,
}

/// Talking to one spot. Every answer is filled up with zeros, so any byte of it can be read.
pub trait Talk {
    fn spot(&self) -> &Spot;
    fn tell(&self, message: &[u8]) -> Option<()>;
    /// The next message that fits, or none when nothing came for half a second.
    fn hear(&self, fits: &dyn Fn(&[u8]) -> bool) -> Option<Vec<u8>>;
    fn set(&self, message: &[u8]) -> Option<()>;
    fn get(&self, number: u8) -> Option<Vec<u8>>;
    fn wait(&self, ms: u64);
}

/// What a device said. Without a name of its own, it is called what the list or the device says.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub name: Option<String>,
    pub kind: Option<&'static str>,
    pub level: u8,
    pub charging: bool,
}

/// A level that can be true. 0 means asleep or off with nearly every maker.
fn full(level: u32, charging: bool) -> Option<Said> {
    (1..=100).contains(&level).then_some(Said { name: None, kind: None, level: level as u8, charging })
}

pub struct Row {
    name: &'static str,
    kind: &'static str,
    maker: u16,
    /// None listed means every model in this spot.
    models: &'static [u16],
    fits: fn(&Spot) -> bool,
    ask: fn(&dyn Talk) -> Option<Vec<Said>>,
}

const fn row(name: &'static str, kind: &'static str, maker: u16, models: &'static [u16], fits: fn(&Spot) -> bool, ask: fn(&dyn Talk) -> Option<Vec<Said>>) -> Row {
    Row { name, kind, maker, models, fits, ask }
}

/// The ways to ask the device at this spot. Nearly always none or one.
pub fn rows(spot: &Spot) -> impl Iterator<Item = &'static Row> {
    ROWS.iter().filter(move |r| r.maker == spot.maker && (r.models.is_empty() || r.models.contains(&spot.model)) && (r.fits)(spot))
}

impl Row {
    /// The name, kind, level and charging of each device that answers. A receiver can have more than one. Empty when the
    /// receiver says that its device is off, and nothing at all when there was no answer.
    pub fn ask(&self, talk: &dyn Talk) -> Option<Vec<(String, &'static str, u8, bool)>> {
        let own = &talk.spot().name;
        // A receiver often only calls itself that.
        let plain = ["receiver", "dongle", "2.4g", "usb device", "wireless device"].iter().any(|w| own.to_lowercase().contains(w));
        let name = if own.is_empty() || plain || !self.models.is_empty() { self.name } else { own };
        Some((self.ask)(talk)?.into_iter().map(|s| (s.name.unwrap_or_else(|| name.into()), s.kind.unwrap_or(self.kind), s.level, s.charging)).collect())
    }

    /// Seconds between two questions. Asking a keyboard more often can keep it awake.
    pub fn rest(&self) -> u64 {
        if self.kind == "keys" || self.name.contains("BlackShark V3") { 300 } else { 55 }
    }
}

const ANY: fn(&Spot) -> bool = |s| s.says > 2;
const VENDOR: fn(&Spot) -> bool = |s| s.page >= 0xff00 && s.says > 2;
const THIRD: fn(&Spot) -> bool = |s| s.side == Some(3) && s.page >= 0xff00 && s.says > 2;
const LONG: fn(&Spot) -> bool = |s| s.hears == 64 && s.says == 64;
const PAGED: fn(&Spot) -> bool = |s| s.feature == 65 && s.page >= 0xff00;
const SHORT: fn(&Spot) -> bool = |s| s.page == 0xff02 && s.hears == 17 && s.says == 17;
const TWENTY: fn(&Spot) -> bool = |s| s.page == 0xff02 && s.usage == 2 && s.hears == 20 && s.says == 20;
const PAD: fn(&Spot) -> bool = |s| s.page == 1 && matches!(s.usage, 4 | 5);
const EVISION: fn(&Spot) -> bool = |s| s.page == 0xff1c && s.usage == 0x92 && s.says >= 32;
/// For makers that use the same spot for devices on a cable, which have no battery to ask about.
const RADIO: fn(&Spot) -> bool = |s| ["wireless", "2.4", "receiver", "dongle"].iter().any(|w| s.name.to_lowercase().contains(w));

static ROWS: &[Row] = &[
    row("HyperX Cloud III S", "head", 0x03f0, &[0x06be, 0x02cc], LONG, cloud_3s),
    row("HyperX Cloud III", "head", 0x03f0, &[0x05b7, 0x0c9d], ANY, cloud_3),
    row("HyperX Cloud II Core", "head", 0x03f0, &[0x069f, 0x0995], ANY, cloud_3),
    row("HyperX Cloud Alpha", "head", 0x03f0, &[0x098d, 0x1743, 0x1765], ANY, cloud_alpha),
    row("HyperX Cloud II", "head", 0x03f0, &[0x0696, 0x018b], |s| s.page == 0xff90, cloud_2),
    row("HyperX Cloud Stinger 2", "head", 0x03f0, &[0x0d93], |s| s.page == 0xff90, cloud_2),
    row("HyperX Cloud II", "head", 0x0951, &[0x1718], ANY, cloud_2_first),
    row("HyperX Cloud Flight S", "head", 0x0951, &[0x16ea, 0x16eb], ANY, cloud_2_first),
    row("HyperX Cloud Flight", "head", 0x0951, &[0x16c4, 0x1723, 0x1749], ANY, cloud_flight),
    row("HyperX Cloud Flight", "head", 0x03f0, &[0x0e90], ANY, cloud_flight),
    row("HyperX Cloud Alpha 2", "head", 0x03f0, &[0x08be], LONG, haste_2),
    row("HyperX Pulsefire Haste 2", "mouse", 0x03f0, &[0x0f98, 0x0d97, 0x0ab5, 0x0da0], LONG, haste_2),
    row("HyperX Pulsefire Haste", "mouse", 0x03f0, &[0x028e, 0x048e], |s| s.side == Some(2) && s.page == 0xff00, haste),
    row("HyperX Pulsefire Dart", "mouse", 0x0951, &[0x16e1], |s| s.side == Some(2) && s.page == 0xff00, haste),

    row("SteelSeries Aerox 3", "mouse", 0x1038, &[0x1838, 0x1878], THIRD, |t| aerox(t, 0xd2)),
    row("SteelSeries Aerox 3", "mouse", 0x1038, &[0x183a, 0x187a], THIRD, |t| aerox(t, 0x92)),
    row("SteelSeries Aerox 5", "mouse", 0x1038, &[0x1852, 0x185c, 0x1860], THIRD, |t| aerox(t, 0xd2)),
    row("SteelSeries Aerox 5", "mouse", 0x1038, &[0x1854, 0x185e, 0x1862], THIRD, |t| aerox(t, 0x92)),
    row("SteelSeries Aerox 9", "mouse", 0x1038, &[0x1858, 0x1874], THIRD, |t| aerox(t, 0xd2)),
    row("SteelSeries Aerox 9", "mouse", 0x1038, &[0x185a, 0x1876], THIRD, |t| aerox(t, 0x92)),
    row("SteelSeries Prime", "mouse", 0x1038, &[0x1840, 0x1848], THIRD, |t| aerox(t, 0xd2)),
    row("SteelSeries Prime", "mouse", 0x1038, &[0x1842, 0x184a], THIRD, |t| aerox(t, 0x92)),
    row("SteelSeries Aerox 3 Gen 2", "mouse", 0x1038, &[0x1890], THIRD, |t| aerox_2(t, 0xd2)),
    row("SteelSeries Aerox 3 Gen 2", "mouse", 0x1038, &[0x1892], THIRD, |t| aerox_2(t, 0x92)),
    row("SteelSeries Rival 3", "mouse", 0x1038, &[0x1830, 0x1872], THIRD, rival),
    row("SteelSeries Rival 650", "mouse", 0x1038, &[0x1726, 0x172b], |s| s.side == Some(0) && s.page >= 0xff00 && s.says > 2, rival),
    row("SteelSeries Apex Pro TKL", "keys", 0x1038, &[0x1644], |s| s.page == 0xffc0, |t| aerox(t, 0xd2)),
    row("SteelSeries Apex Pro TKL", "keys", 0x1038, &[0x1646], |s| s.page == 0xffc0, |t| aerox(t, 0x92)),
    row("SteelSeries Arctis 1", "head", 0x1038, &[0x12b3, 0x12b6], THIRD, arctis_1),
    row("SteelSeries Arctis 7X", "head", 0x1038, &[0x12d7], THIRD, arctis_1),
    row("SteelSeries Arctis 7P", "head", 0x1038, &[0x12d5], THIRD, arctis_1),
    row("SteelSeries Arctis 7", "head", 0x1038, &[0x1260, 0x12ad], |s| s.side == Some(5) && s.says > 2, arctis_7),
    row("SteelSeries Arctis Pro", "head", 0x1038, &[0x1252, 0x1280], |s| s.side == Some(5) && s.says > 2, arctis_7),
    row("SteelSeries Arctis 9", "head", 0x1038, &[0x12c2, 0x12c4], VENDOR, arctis_9),
    row("SteelSeries Arctis 7+", "head", 0x1038, &[0x220e, 0x2212, 0x2216, 0x2236], THIRD, arctis_7_plus),
    row("SteelSeries Arctis Nova 7", "head", 0x1038, &[0x2202, 0x22a1, 0x227e, 0x223a, 0x22a9, 0x227a], THIRD, nova_7),
    row("SteelSeries Arctis Nova 7X", "head", 0x1038, &[0x2206, 0x22a4, 0x22a5, 0x2258, 0x229e, 0x22ad], THIRD, nova_7),
    row("SteelSeries Arctis Nova 7P", "head", 0x1038, &[0x220a, 0x22a7, 0x2298], THIRD, nova_7),
    row("SteelSeries Arctis Nova 5", "head", 0x1038, &[0x2232, 0x2253], THIRD, nova_5),
    row("SteelSeries Arctis Nova 3P", "head", 0x1038, &[0x2269, 0x226d], THIRD, nova_5),
    row("SteelSeries Arctis GameBuds", "head", 0x1038, &[0x230a], THIRD, game_buds),
    row("SteelSeries Arctis Nova Pro", "head", 0x1038, &[0x12e0, 0x12e5, 0x225d], |s| s.side == Some(4) && s.says > 2, nova_pro),

    row("Razer BlackShark V2 HyperSpeed", "head", 0x1532, &[0x0565], LONG, |t| razer_head(t, 0x80)),
    row("Razer BlackShark V2 HyperSpeed", "head", 0x1532, &[0x056e], LONG, |t| razer_head(t, 0)),
    row("Razer BlackShark V3", "head", 0x1532, &[0x057a], LONG, |t| razer_head(t, 0x80)),
    row("Razer Kraken V4", "head", 0x1532, &[0x056c], LONG, |t| razer_head(t, 0x80)),
    row("Razer Kraken V4 Pro", "head", 0x1532, &[0x0568], LONG, |t| razer_head(t, 0x80)),
    row("Razer Kraken V4 Pro", "head", 0x1532, &[0x0567], LONG, |t| razer_head(t, 0)),
    row("Razer Kraken Kitty V3 Pro", "head", 0x1532, &[0x0588], LONG, |t| razer_head(t, 0x80)),
    row("Razer Kraken Kitty V3 Pro", "head", 0x1532, &[0x0587], LONG, |t| razer_head(t, 0)),
    row("Razer BlackShark V2 Pro", "head", 0x1532, &[0x0528], |s| s.page == 0xff00 && s.feature == 64, shark_2_pro),
    // Every Razer mouse and keyboard has the same way. One without a battery says it doesn't know the question.
    row("Razer device", "mouse", 0x1532, &[], |s| s.feature == 91 && !s.name.contains("Blade"), razer),

    row("Corsair Void", "head", 0x1b1c, &[0x0a0c, 0x0a2b, 0x1b1c, 0x1b23, 0x1b25, 0x1b27, 0x0a14, 0x0a16, 0x0a1a, 0x0a51, 0x0a55, 0x0a75], |s| s.page == 0xffc5, void),
    row("Corsair headset", "head", 0x1b1c, &[], |s| s.page == 0xff42 && s.hears == 64 && s.says == 64, corsair_head),
    row("Corsair device", "mouse", 0x1b1c, &[], |s| s.page == 0xff42 && s.hears >= 65 && s.says >= 65, corsair),
    row("Corsair Sabre v2 Pro", "mouse", 0x1b1c, &[0x2b2a, 0x2b28, 0x2b34, 0x2b29, 0x2b35, 0x2b25], SHORT, compx),

    // One chip maker's way, which many smaller brands use under their own names.
    row("Wireless mouse", "mouse", 0x3554, &[], SHORT, compx),
    row("ATK mouse", "mouse", 0x373b, &[], SHORT, compx),
    row("Pulsar mouse", "mouse", 0x3710, &[], SHORT, compx),
    row("G-Wolves mouse", "mouse", 0x33e4, &[], SHORT, compx),
    row("Dareu mouse", "mouse", 0x260d, &[], SHORT, compx),
    row("Hecate G5M Pro", "mouse", 0x35bb, &[0xd3fb], SHORT, compx),
    row("Cherry Xtrfy mouse", "mouse", 0x046a, &[0x0330], SHORT, compx),
    row("Hitscan Hyperlight", "mouse", 0x3770, &[], SHORT, compx),
    row("Glorious Model O", "mouse", 0x258a, &[0x2022, 0x2011], PAGED, paged),
    row("Glorious Model D", "mouse", 0x258a, &[0x2023, 0x2012], PAGED, paged),
    row("Glorious Model O 2 Pro", "mouse", 0x258a, &[0x2033, 0x2019, 0x201b], PAGED, paged),
    row("Lamzu mouse", "mouse", 0x37b0, &[], PAGED, paged),
    row("WLmouse", "mouse", 0x36a7, &[], PAGED, paged),
    row("Attack Shark mouse", "mouse", 0x373e, &[], PAGED, paged),
    row("Attack Shark", "mouse", 0x3151, &[], |s| s.side == Some(2) && s.page == 0xffff && s.usage == 2 && s.feature >= 7 && RADIO(s), rongyuan),
    row("Wireless mouse", "mouse", 0x25aa, &[0x4008], |s| s.side == Some(2) && s.page == 0xffff && s.feature >= 7, rongyuan),
    row("Wireless mouse", "mouse", 0x374a, &[0xa205], |s| s.side == Some(2) && s.page == 0xffff && s.feature >= 7, rongyuan),

    row("AULA keyboard", "keys", 0x3554, &[0xfa09], TWENTY, aula),
    row("AULA F75 Max", "keys", 0x3554, &[0xfb40], TWENTY, aula),
    // AULA, Ajazz, Epomaker and others all use this receiver, and it doesn't say whose keyboard it is.
    row("Wireless keyboard", "keys", 0x05ac, &[0x024f], TWENTY, aula),
    row("Wireless keyboard", "keys", 0x05ac, &[0x024f], |s| s.side == Some(3) && s.page == 0xff60 && s.usage == 0x61 && s.hears == 33 && s.says == 33, sonix),
    row("Ajazz keyboard", "keys", 0x0c45, &[0xfefe, 0xfdfd], |s| s.page == 0xff60 && s.usage == 0x61 && s.hears == 33 && s.says == 33, sonix),
    row("Ajazz keyboard", "keys", 0x0c45, &[0xfefc], |s| s.page == 0xff80 && s.hears == 33 && s.says == 33, sonix),
    row("MCHOSE keyboard", "keys", 0x41e4, &[0x2001], TWENTY, aula),
    row("VGN V98 Pro", "keys", 0x258a, &[0x024f, 0x027f], TWENTY, aula),
    row("VGN V87", "keys", 0x258a, &[0x027b], TWENTY, aula),
    row("Wireless keyboard", "keys", 0x258a, &[0x01bb], TWENTY, aula),
    row("VGN N75", "keys", 0x391d, &[0x2a01], TWENTY, aula),
    row("VGN V108", "keys", 0x391d, &[0x2a02], TWENTY, aula),
    row("AULA X9 Ultra", "mouse", 0x320f, &[0x22a0], EVISION, |t| evision(t, &[0x04, 0, 0, 0x1a])),
    row("Ajazz AK992", "keys", 0x320f, &[0x50c3], EVISION, |t| evision(t, &[0x04, 1, 0, 0x1a])),
    row("VGN keyboard", "keys", 0x320f, &[0x5088], |s| EVISION(s) && !s.name.contains("ATK"), |t| evision(t, &[0x04, 0, 0, 0x1a, 0x06])),
    row("ATK keyboard", "keys", 0x320f, &[0x5088], |s| EVISION(s) && s.name.contains("ATK"), |t| evision(t, &[0x04, 1, 0, 0x1a])),
    row("ATK Z87", "keys", 0x373b, &[0x1012], EVISION, |t| evision(t, &[0x04, 1, 0, 0x1a])),
    row("Cherry MX 2.0S", "keys", 0x046a, &[0x01ac, 0x01e0, 0x01de], EVISION, |t| evision(t, &[0x04, 0x20, 0, 0x1a, 0x06])),
    row("Cherry MX 3.0S", "keys", 0x046a, &[0x00ea, 0x00e3], EVISION, |t| evision(t, &[0x04, 0x72, 0, 0x1a, 0x03, 0, 0, 0x55])),
    row("Cherry Pixiu 75", "keys", 0x046a, &[0x01e4], EVISION, |t| evision(t, &[0x04, 0x72, 0, 0x1a, 0x03, 0, 0, 0x55])),
    row("Akko Dash", "mouse", 0x38ee, &[0x000c, 0x000f], EVISION, |t| evision(t, &[0x04, 0x72, 0, 0x1a, 0x03, 0, 0, 0x55])),
    row("Wireless keyboard", "keys", 0x1a2c, &[0x8fff], |s| s.side == Some(0) && s.page == 0xff02 && s.says == 65, semico),
    row("Alienware Pro keyboard", "keys", 0x413c, &[0x211d], |s| s.page == 0xff00 && s.feature == 65, alienware),

    row("Keychron mouse", "mouse", 0x3434, &[0xd026, 0xd028, 0xd029], |s| s.page == 0xffc1 && s.says >= 21, keychron_8k),
    row("Keychron mouse", "mouse", 0x3434, &[0xd030, 0xd031], |s| s.page == 0x8c && s.feature >= 20, keychron_1k),
    row("Machenike L7", "mouse", 0x248a, &[0xff4c], |s| s.page == 0x8c && s.feature >= 20, keychron_1k),
    row("Vaxee mouse", "mouse", 0x3057, &[], |s| s.page == 0xff05 && s.feature >= 64, vaxee),
    row("Ninjutso Sora V2", "mouse", 0x1915, &[0xae1c, 0xae11], |s| s.page == 0xffa0 && s.feature >= 32, ninjutso),
    row("Sprime PM1", "mouse", 0x1915, &[0xac1c, 0xac11, 0xac12, 0xac13], |s| s.page == 0xffa0 && s.feature >= 32, ninjutso),
    row("Ninjutso Ten", "mouse", 0x093a, &[0xeb01, 0xe020], |s| s.page == 0xff01 && s.feature == 16, ninjutso_ten),
    row("Endgame Gear mouse", "mouse", 0x3367, &[0x1970], |s| s.page == 0xff01 && s.feature >= 64, endgame),
    row("Cooler Master mouse", "mouse", 0x2516, &[0x01b7, 0x0169, 0x0167], |s| s.side == Some(3) && s.page == 0xff0a, cooler_master),
    row("Zowie EC-CW", "mouse", 0x04a5, &[0x8006], |s| s.says == 65 && s.hears >= 5, zowie),
    row("Roccat Kone Pro Air", "mouse", 0x1e7d, &[0x2c8e], |s| s.side == Some(2) && s.page == 0xff00 && s.says > 2, roccat),
    row("Redragon mouse", "mouse", 0x258a, &[0x002f], |s| s.side == Some(1) && s.page == 0xff00 && s.feature == 8, redragon),
    row("Royal Kludge MG6 Pro", "mouse", 0x2e3c, &[0x00a6, 0x00e6], |s| s.page == 0xff00 && s.says == 65, royal_kludge),
    row("Asus mouse", "mouse", 0x0b05, &[0x1ace, 0x1ad0], |s| s.side == Some(2) && s.page == 0xff01 && s.says >= 64, |t| asus(t, &[0x03, 0x12, 0x07])),
    row("Asus mouse", "mouse", 0x0b05, &[], |s| s.page == 0xff01 && s.says >= 64 && !matches!(s.model, 0x1ace | 0x1ad0) && RADIO(s), |t| asus(t, &[0, 0x12, 0x07])),

    row("Asus ROG Pelta", "head", 0x0b05, &[0x1b84], |s| s.page == 0xff00 && s.says == 64, asus_head),
    row("Asus ROG Delta II", "head", 0x0b05, &[0x1afa, 0x1d41], |s| s.page == 0xff00 && s.says == 64, asus_head),
    row("Asus ROG Cetra", "head", 0x0b05, &[0x1ad3], |s| s.page == 0xff00 && s.says == 64, asus_head),
    row("Audeze Maxwell", "head", 0x3329, &[], |s| s.page == 0xff13 && s.says == 62, airoha),
    row("AKG N9 Hybrid", "head", 0x0ecb, &[0x20d9], |s| s.page == 0xff13 && s.says == 62, airoha),
    row("Skullcandy PLYR", "head", 0x34f0, &[0x3210, 0x5310], |s| s.page == 0xff13 && s.says == 62, airoha),
    row("JBL Quantum", "head", 0x0ecb, &[0x2125, 0x2126, 0x213b, 0x213d, 0x2127, 0x2128, 0x213e, 0x2140, 0x218d, 0x218e, 0x21a7, 0x21a9, 0x219a, 0x219b], |s| s.page == 0xff12 && s.feature >= 12, quantum),
    row("JBL Quantum", "head", 0x0ecb, &[0x206b, 0x2115, 0x205c, 0x2069, 0x2088], |s| s.feature >= 2, quantum_first),
    row("Jabra headset", "head", 0x0b0e, &[0x24c7, 0x24c8, 0x24c9, 0x24ca, 0x2e50, 0x2e51, 0x2e56, 0x2e57], |s| s.page == 0xff00 && s.says == 64, jabra),
    row("Fractal Scape", "head", 0x36bc, &[0x0001, 0x2001], |s| s.page == 0xff00 && s.says == 64, fractal),
    row("MCHOSE X9", "head", 0x3837, &[0x6045], |s| s.page == 0xff90 && s.says > 2, plain_head),
    row("Fifine HT6", "head", 0x3142, &[0x00c3], |s| s.page == 0xff90 && s.says > 2, plain_head),
    row("ATK N9 V2", "head", 0x373b, &[0x1262, 0x12d4, 0x12d6], |s| s.page == 0xff90 && s.says > 2, plain_head),
    row("A7 Pro", "head", 0x38a6, &[0x0001], |s| s.page == 0xff90 && s.says > 2, plain_head),
    row("Sony Pulse 3D", "head", 0x054c, &[0x0d5e], |s| s.page == 0xff01 && s.usage == 0x20, |t| {
        let said = t.hear(&|r| r[4] & 8 != 0)?;
        full(said[3].into(), false).map(one)
    }),

    row("DualSense", "pad", 0x054c, &[0x0ce6, 0x0df2], PAD, dualsense),
    row("DualShock 4", "pad", 0x054c, &[0x05c4, 0x09cc, 0x0ba0], PAD, dualshock),
    row("Switch Pro Controller", "pad", 0x057e, &[0x2009], PAD, nintendo),
    row("Joy-Con (L)", "pad", 0x057e, &[0x2006], PAD, nintendo),
    row("Joy-Con (R)", "pad", 0x057e, &[0x2007], PAD, nintendo),
    row("8BitDo Ultimate 2", "pad", 0x2dc8, &[0x6012], |s| PAD(s) && s.hears == 34, |t| {
        let said = t.hear(&|r| r[0] == 1)?;
        full((said[14] & 0x7f).into(), said[14] & 0x80 != 0).map(one)
    }),
    row("8BitDo Ultimate 2", "pad", 0x2dc8, &[0x310b, 0x6013], |s| matches!(s.page, 0xff7a | 0xffa0) && s.says >= 64, eightbitdo),
    row("Flydigi Vader 5 Pro", "pad", 0x37d7, &[0x2401], |s| s.page == 0xffa0, |t| flydigi(t, &[0, 0x5a, 0xa5, 1, 2, 0], 20)),
    row("Flydigi Apex 5", "pad", 0x37d7, &[0x2501], |s| s.page == 0xffa0, |t| flydigi(t, &[3, 0x5a, 0xa5, 1, 2, 0], 20)),
    row("Flydigi Apex 6", "pad", 0x37d7, &[0x2502], |s| s.page == 0xffa0, |t| flydigi(t, &[0, 0x5a, 0xa5, 1, 2, 0], 10)),
    row("GameSir controller", "pad", 0x3537, &[0x103e], |s| s.page == 0xffa0, |t| {
        let said = ask(t, &[0x07, 0x03, 0x0a, 0x01], &|r| r[0] == 6 && r[2..4] == [0x0a, 1] && r[1] >= 14)?;
        full(said[13].into(), false).map(one)
    }),
    row("Beitong KP40D", "pad", 0x20bc, &[0x515c], |s| s.side == Some(1) && s.page == 0xff, |t| {
        let said = ask(t, &[0x02, 0x15], &|r| r[..2] == [0x02, 0x15])?;
        full(said[2].into(), said[4] == 0x51).map(one)
    }),
    row("Nvidia Shield Controller", "pad", 0x0955, &[0x7214], |s| s.says >= 33 && s.hears >= 33, |t| {
        let said = ask(t, &[0x04, 0x07, 0], &|r| r[0] == 3)?;
        full(said[14].into(), false).map(one)
    }),
    row("Steam Controller", "pad", 0x28de, &[0x1304, 0x1305], |s| s.page == 0xff00 && s.hears >= 15, |t| {
        let said = t.hear(&|r| r[0] == 0x43)?;
        full(said[2].into(), said[1] == 2).map(one)
    }),
];

fn one(said: Said) -> Vec<Said> {
    vec![said]
}

fn ask(t: &dyn Talk, message: &[u8], fits: &dyn Fn(&[u8]) -> bool) -> Option<Vec<u8>> {
    t.tell(message)?;
    t.hear(fits)
}

/// Asks through a feature report, and looks again while the device is still busy with it.
fn fetch(t: &dyn Talk, message: &[u8], tries: u32, ms: u64, fits: &dyn Fn(&[u8]) -> bool) -> Option<Vec<u8>> {
    t.set(message)?;
    (0..tries).find_map(|_| {
        t.wait(ms);
        t.get(message[0]).filter(|r| fits(r))
    })
}

/// What follows `echo`, for makers whose devices may or may not number their messages.
fn after<'a>(said: &'a [u8], echo: &[u8]) -> Option<&'a [u8]> {
    (0..2).find_map(|at| said[at..].strip_prefix(echo))
}

/// How full a usual battery cell with this many millivolts is, for devices that say nothing better. Only about right.
pub fn volts(mv: u16) -> u32 {
    const CURVE: [(u16, u32); 11] = [(3450, 0), (3680, 10), (3740, 20), (3770, 30), (3790, 40), (3820, 50), (3870, 60), (3920, 70), (3980, 80), (4060, 90), (4150, 100)];
    let Some(at) = CURVE.iter().position(|(v, _)| mv < *v) else { return 100 };
    if at == 0 {
        return 0;
    }
    let ((low, from), (high, to)) = (CURVE[at - 1], CURVE[at]);
    from + (to - from) * u32::from(mv - low) / u32::from(high - low)
}

fn xor(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |all, b| all ^ b)
}

// HyperX

fn cloud_3s(t: &dyn Talk) -> Option<Vec<Said>> {
    let about = |what: u8| ask(t, &[0x0c, 2, 3, 1, 0, what], &|r| r[0] == 0x0c && r[5] == what).map(|r| r[6]);
    // The receiver still knows the last level of a headset that is off.
    if about(0x02)? != 2 {
        return Some(Vec::new());
    }
    full(about(0x06)?.into(), about(0x48) == Some(1)).map(one)
}

fn cloud_3(t: &dyn Talk) -> Option<Vec<Said>> {
    let about = |what: u8| ask(t, &[0x66, what], &|r| r[..2] == [0x66, what]);
    let said = about(0x89)?;
    if said[2] == 0 && said[3] == 0 {
        return Some(Vec::new());
    }
    full(said[4].into(), about(0x8a).is_some_and(|r| r[2] == 1)).map(one)
}

fn cloud_alpha(t: &dyn Talk) -> Option<Vec<Said>> {
    let about = |what: u8| ask(t, &[0x21, 0xbb, what], &|r| r[..3] == [0x21, 0xbb, what]).map(|r| r[3]);
    if about(0x03)? == 1 {
        return None;
    }
    full(about(0x0b)?.into(), about(0x0c) == Some(1)).map(one)
}

fn cloud_2(t: &dyn Talk) -> Option<Vec<Said>> {
    let about = |what: u8| ask(t, &[0x06, 0xff, 0xbb, what], &|r| r[..4] == [0x06, 0xff, 0xbb, what]);
    full(about(2)?[7].into(), about(3).is_some_and(|r| r[4] == 1)).map(one)
}

fn cloud_2_first(t: &dyn Talk) -> Option<Vec<Said>> {
    let about = |what: u8| ask(t, &[0x06, 0, 2, 0, 0x9a, 0, 0, 0x68, 0x4a, 0x8e, 0x0a, 0, 0, 0, 0xbb, what], &|r| r[0] == 0x0b && r[2..4] == [0xbb, what]);
    full(about(2)?[7].into(), about(3).is_some_and(|r| r[4] == 1)).map(one)
}

fn cloud_flight(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = ask(t, &[0x21, 0xff, 0x05], &|r| r[..3] == [0x21, 0xff, 0x05])?;
    let mv = u16::from_be_bytes([said[3], said[4]]);
    // On the cable it only says so, by going above what a battery can have.
    if !(3000..=4107).contains(&mv) { None } else { full(volts(mv).max(1), false).map(one) }
}

fn haste_2(t: &dyn Talk) -> Option<Vec<Said>> {
    if ask(t, &[0x52, 1], &|r| r[..2] == [0x53, 1]).is_some_and(|r| r[2] == 0) {
        return None;
    }
    let said = ask(t, &[0x50, 2], &|r| r[..2] == [0x51, 2])?;
    full(said[2].into(), said[3] == 1).map(one)
}

fn haste(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = ask(t, &[0, 0x51], &|r| r[1] == 0x51)?;
    full(said[5].into(), said[6] == 1).map(one)
}

// SteelSeries

fn aerox(t: &dyn Talk, what: u8) -> Option<Vec<Said>> {
    let said = ask(t, &[0, what], &|r| r[1] == what || r[1..3] == [0x40, 0xff])?;
    if said[1] != what || !(1..=21).contains(&(said[2] & 0x7f)) {
        return None;
    }
    // In steps of 5, and the lowest one is not quite empty.
    full((u32::from(said[2] & 0x7f) * 5 - 5).max(1), said[2] & 0x80 != 0).map(one)
}

fn aerox_2(t: &dyn Talk, what: u8) -> Option<Vec<Said>> {
    let said = ask(t, &[0, what], &|r| r[1] == what || r[1..3] == [0x40, 0xff])?;
    (said[1] == what).then(|| full(said[3].into(), said[2] == 1))?.map(one)
}

fn rival(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = ask(t, &[0, 0xaa, 1], &|_| true)?;
    full(said[1].into(), said[3] != 0).map(one)
}

fn arctis_1(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = ask(t, &[0x06, 0x12], &|r| r[..2] == [0x06, 0x12])?;
    (said[2] != 1).then(|| full(said[3].into(), false))?.map(one)
}

fn arctis_7(t: &dyn Talk) -> Option<Vec<Said>> {
    full(ask(t, &[0x06, 0x18], &|r| r[..2] == [0x06, 0x18])?[2].into(), false).map(one)
}

fn arctis_9(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = ask(t, &[0, 0x20], &|_| true)?;
    (said[5] != 0xff && said[4] >= 0x64).then(|| full((u32::from(said[4].min(0x9a) - 0x64) * 100 / 0x36).max(1), said[5] == 1))?.map(one)
}

fn status(t: &dyn Talk) -> Option<Vec<u8>> {
    ask(t, &[0, 0xb0], &|r| r[1] == 0xb0)
}

fn arctis_7_plus(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = status(t)?;
    (said[2] != 1).then(|| full((u32::from(said[3].min(4)) * 25).max(5), said[4] == 1))?.map(one)
}

fn nova_7(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = status(t)?;
    if said[2] != 3 || said[4] == 0 {
        return None;
    }
    // Before an update from SteelSeries these only know five steps, and have another number.
    let steps = matches!(t.spot().model, 0x2202 | 0x2206 | 0x220a | 0x223a | 0x227a | 0x22a4);
    full(if steps { (u32::from(said[3].min(4)) * 25).max(5) } else { said[3].into() }, matches!(said[4], 1 | 2)).map(one)
}

fn nova_5(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = status(t)?;
    (said[2] != 2).then(|| full(said[4].into(), said[5] == 1))?.map(one)
}

fn game_buds(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = status(t)?;
    // The emptier one of those that are out of the case.
    full([(said[4], said[6]), (said[5], said[7])].into_iter().filter(|b| b.0 == 3).map(|b| b.1).min()?.into(), false).map(one)
}

fn nova_pro(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = ask(t, &[0x06, 0xb0], &|r| r[..2] == [0x06, 0xb0])?;
    (said[15] != 1).then(|| full((u32::from(said[6].min(8)) * 100 / 8).max(5), said[15] == 2))?.map(one)
}

// Razer

fn razer(t: &dyn Talk) -> Option<Vec<Said>> {
    let about = |device: u8, what: u8| {
        let mut message = [0u8; 91];
        (message[2], message[6], message[7], message[8]) = (device, 2, 7, what);
        message[89] = xor(&message[3..89]);
        // 1 is "still busy". Synapse uses the same way in, so the answer must be to our question.
        fetch(t, &message, 8, 50, &|r| r[1] > 1 && r[7..9] == [7, what])
    };
    for device in [0x1f, 0x3f, 0xff, 0x9f] {
        match about(device, 0x80) {
            Some(r) if r[1] == 2 => {
                // From 0 to 255. Some say 0 when they have no battery or are asleep.
                let level = u32::from(r[10]) * 100 / 255;
                let charging = about(device, 0x84).is_some_and(|r| r[1] == 2 && r[10] == 1);
                let name = t.spot().name.to_lowercase();
                let kind = ["blackwidow", "deathstalker", "huntsman", "keyboard", "joro"].iter().any(|w| name.contains(w)).then_some("keys");
                return (r[10] > 0).then(|| full(level.max(1), charging))?.map(|s| one(Said { kind, ..s }));
            }
            // It doesn't know the question, so it has no battery.
            Some(r) if r[1] == 5 => return None,
            _ => {}
        }
    }
    None
}

fn razer_head(t: &dyn Talk, route: u8) -> Option<Vec<Said>> {
    let about = |what: u8| {
        let mut message = [0u8; 64];
        (message[0], message[2], message[6], message[9], message[10]) = (2, 0x60, 4, route, what);
        message[62] = xor(&message[..62]);
        ask(t, &message, &|r| r[0] == 2 && r[9..12] == [route, what, 1]).map(|r| r[13])
    };
    full(about(0x21)?.into(), about(0x2a) == Some(1)).map(one)
}

fn shark_2_pro(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = fetch(t, &[0xff, 0x0a, 0, 0xfd, 0x04, 0x12, 0xf1, 0x02, 0x05], 5, 100, &|r| r[..9] == [0xff, 0x0f, 0x05, 0xfe, 0x12, 0x04, 0x1f, 0x08, 0x05])?;
    (said[12] > 0).then(|| full(said[14].into(), said[11] == 9))?.map(one)
}

// Corsair

fn void(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = ask(t, &[0xc9, 0x64], &|r| r[0] == 0x64)?;
    // The top bit is whether the microphone is up.
    (said[4] != 0).then(|| full((said[2] & 0x7f).into(), said[4] == 5))?.map(one)
}

fn tenths(level: u32) -> u32 {
    if level == 0 { 0 } else { (level / 10).max(1) }
}

fn corsair_head(t: &dyn Talk) -> Option<Vec<Said>> {
    // 9 is a headset behind this receiver, 8 one on its own cable.
    [9, 8].into_iter().find_map(|who| {
        let about = |what: u8| ask(t, &[2, who, 2, what], &|r| r[0] == 1 && r[2] == 2).filter(|r| r[3] == 0).map(|r| u32::from_le_bytes([r[4], r[5], r[6], r[7]]));
        full(tenths(about(0x0f)?), about(0x10) == Some(1)).map(one)
    })
}

fn corsair(t: &dyn Talk) -> Option<Vec<Said>> {
    // 8 is the receiver itself or a device on its cable, and the ones behind a receiver follow.
    let about = |who: u8, what: u8| {
        let said = ask(t, &[0, who, 2, what], &|r| r[1] & 7 == who & 7 && r[2] == 2)?;
        (said[3] == 0).then(|| u32::from_le_bytes([said[4], said[5], said[6], said[7]]))
    };
    let heard: Vec<Said> = match about(8, 0x36) {
        Some(there) => (1..=7).filter(|n| there >> n & 1 != 0).map(|n| 8 + n).collect(),
        None => vec![8],
    }.into_iter().filter_map(|who| {
        let said = full(tenths(about(who, 0x0f)?), about(who, 0x10) == Some(1))?;
        let found = CORSAIR.iter().find(|c| Some(c.0) == about(who, 0x12));
        Some(Said { name: found.map(|c| format!("Corsair {}", c.1)), kind: found.map(|c| c.2), ..said })
    }).collect();
    Some(heard)
}

const CORSAIR: &[(u32, &str, &str)] = &[
    (0x1b7e, "Dark Core RGB Pro SE", "mouse"), (0x1b80, "Dark Core RGB Pro", "mouse"), (0x1b4c, "Ironclaw Wireless", "mouse"), (0x2b32, "Ironclaw Wireless SE", "mouse"),
    (0x1b5e, "Harpoon Wireless", "mouse"), (0x2b2e, "Harpoon V2 Wireless", "mouse"), (0x1b98, "Sabre RGB Pro", "mouse"), (0x1bb5, "M65 RGB Ultra", "mouse"), (0x1bd6, "M65 RGB Ultra", "mouse"),
    (0x1bf1, "M75 Wireless", "mouse"), (0x2b08, "M75 Wireless", "mouse"), (0x1bf2, "M75 Air", "mouse"), (0x1bdb, "Scimitar Elite", "mouse"), (0x2b22, "Scimitar Elite SE", "mouse"),
    (0x1bb8, "Nightsabre", "mouse"), (0x1bb2, "Darkstar", "mouse"), (0x1bfb, "M55 Wireless", "mouse"),
    (0x1b6e, "K57 RGB", "keys"), (0x1bab, "K100 Air", "keys"), (0x1bb6, "K70 Pro Mini", "keys"), (0x1bd3, "K70 Pro Mini", "keys"), (0x2b02, "K70 Core TKL", "keys"),
    (0x2b10, "K65 Plus", "keys"), (0x2b11, "K65 Plus", "keys"), (0x2b23, "K65 Plus", "keys"), (0x2b04, "Makr 75", "keys"),
];

// The chips that many smaller brands share

fn compx(t: &dyn Talk) -> Option<Vec<Said>> {
    let about = |what: u8| {
        let mut message = [0u8; 17];
        (message[0], message[1]) = (8, what);
        // All 17 bytes together make 0x55.
        message[16] = 0x55u8.wrapping_sub(8 + what);
        ask(t, &message, &|r| r[..2] == [8, what]).filter(|r| r[2] == 0)
    };
    if about(3).is_some_and(|r| r[5] > 0 && r[6] == 0) {
        return None;
    }
    let said = about(4)?;
    full(said[6].into(), said[5] >= 2 && said[7] != 0).map(one)
}

fn paged(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = fetch(t, &[0, 0, 0, 2, 2, 0, 0x83], 5, 60, &|r| r[1] == 0xa1 && r[6] == 0x83)?;
    full(said[8].into(), said[7] == 1).map(one)
}

fn rongyuan(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = fetch(t, &[0, 0xf7], 3, 50, &|r| r[2..7] != [0; 5])?;
    let name = |kind: &str| Some(format!("{} {kind}", if t.spot().maker == 0x3151 { "Attack Shark" } else { "Wireless" }));
    Some([(2, 4, "keyboard", "keys"), (3, 5, "mouse", "mouse")].into_iter().filter(|(_, off, ..)| said[*off] == 0)
        .filter_map(|(at, _, what, kind)| Some(Said { name: name(what), kind: Some(kind), ..full(said[at].into(), false)? })).collect())
}

fn aula(t: &dyn Talk) -> Option<Vec<Said>> {
    let mut message = [0u8; 20];
    (message[0], message[1], message[2]) = (0x13, 0x4a, 1);
    message[19] = message.iter().fold(0, |all, b| all + b);
    let said = ask(t, &message, &|r| r[0] == 0x13 && r[1] & 0x7f == 0x4a && r[4..19] != [0; 15])?;
    full(said[5].into(), said[6] >> 4 == 1).map(one)
}

fn sonix(t: &dyn Talk) -> Option<Vec<Said>> {
    let mut message = [0u8; 33];
    (message[1], message[2], message[32]) = (0x20, 1, 0x21);
    if let Some(said) = ask(t, &message, &|r| r[1..4] == [0x20, 1, 0]) {
        return full(said[4].into(), false).map(one);
    }
    let said = ask(t, &[0, 0xaa, 0x10, 0x18], &|r| r[1..3] == [0x55, 0x10])?;
    full(said[26].into(), said[27] == 1).map(one)
}

fn evision(t: &dyn Talk, message: &[u8]) -> Option<Vec<Said>> {
    let said = ask(t, message, &|r| r[0] == 4 && matches!(r[3], 0x1a | 0xff))?;
    (said[3] == 0x1a).then(|| full(said[8].into(), said[9] == 1))?.map(one)
}

fn semico(t: &dyn Talk) -> Option<Vec<Said>> {
    const ECHO: [u8; 5] = [0xaa, 0x55, 0xcc, 0x33, 0x0e];
    let said = ask(t, &[0, 0xaa, 0x55, 0xcc, 0x33, 0x0e], &|r| after(r, &ECHO).is_some())?;
    let said = after(&said, &ECHO)?;
    (said[1] != 0).then(|| full(said[0].into(), false))?.map(one)
}

fn alienware(t: &dyn Talk) -> Option<Vec<Said>> {
    t.set(&[0, 0x0e, 0xa1])?;
    let said = t.hear(&|r| after(r, &[0x0e, 0xa1]).is_some())?;
    let said = after(&said, &[0x0e, 0xa1])?;
    full(said[0].into(), said[1] == 4).map(one)
}

// Mice with a way of their own

fn keychron_8k(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = ask(t, &[0xb3, 6], &|r| r[..2] == [0xb4, 6])?;
    full((said[20] & 0x7f).into(), said[20] & 0x80 != 0).map(one)
}

fn keychron_1k(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = fetch(t, &[0x51, 6], 4, 40, &|r| r[1..3] == [6, 1])?;
    (said[10] & 8 != 0).then(|| full(said[11].into(), said[12] == 1))?.map(one)
}

fn vaxee(t: &dyn Talk) -> Option<Vec<Said>> {
    let about = |what: u8| fetch(t, &[0x0e, 0xa5, what, 1, 1], 2, 100, &|r| r[..3] == [0x0e, 0xa5, what] && r[4] == 1).map(|r| r[5]);
    full(u32::from(about(0x0b)?) * 5, about(0x10).is_some_and(|c| c != 0)).map(one)
}

fn ninjutso(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = fetch(t, &[5, 0x15, 0, 0, 1], 4, 40, &|r| r[..2] == [5, 0x15])?;
    full(said[9].into(), said[10] != 0).map(one)
}

fn ninjutso_ten(t: &dyn Talk) -> Option<Vec<Said>> {
    let about = |what: u8| fetch(t, &[6, what, 0, 0, 1], 3, 30, &|r| r[..2] == [6, what]).map(|r| r[8]);
    full(about(0x12)?.into(), about(0x11).is_some_and(|c| c != 0)).map(one)
}

fn endgame(t: &dyn Talk) -> Option<Vec<Said>> {
    full(fetch(t, &[0xa1, 0xb4, 0], 5, 50, &|r| r[1] == 1)?[16].into(), false).map(one)
}

fn cooler_master(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = ask(t, &[0, 0x46, 0x81, 0], &|r| after(r, &[0x47, 0x81]).is_some())?;
    let said = after(&said, &[0x47, 0x81])?;
    full(said[8].into(), said[9] != 0).map(one)
}

fn zowie(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = ask(t, &[0, 0xa5, 3], &|r| r[4] == 0xec)?;
    (3000..=4500).contains(&u16::from_le_bytes([said[1], said[2]])).then(|| full(said[3].into(), false))?.map(one)
}

fn roccat(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = ask(t, &[0, 0x90, 0x0a], &|r| after(r, &[0x90, 0x0a]).is_some())?;
    let said = after(&said, &[0x90, 0x0a])?;
    (said[0] == 4 && said[3] == said[8]).then(|| full(said[3].into(), false))?.map(one)
}

fn redragon(t: &dyn Talk) -> Option<Vec<Said>> {
    fetch(t, &[5, 0x80], 3, 40, &|r| r[..3] == [5, 0x80, 1])?;
    full(fetch(t, &[5, 0x90], 3, 40, &|r| r[..3] == [5, 0x90, 0x11])?[3].into(), false).map(one)
}

fn royal_kludge(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = ask(t, &[1, 1, 2, 1], &|r| r[..3] == [1, 1, 2])?;
    (said[3] & 0x10 != 0).then(|| full(u16::from_le_bytes([said[6], said[7]]).into(), said[10] != 0))?.map(one)
}

fn asus(t: &dyn Talk, message: &[u8; 3]) -> Option<Vec<Said>> {
    let said = ask(t, message, &|r| r[0] == message[0] && (r[1..3] == [0x12, 7] || r[1..3] == [0xff, 0xaa]))?;
    // Older mice count in quarters, from 0 to 4, and there is no telling those from a nearly empty newer one.
    (said[1] == 0x12 && said[5] > 4).then(|| full(said[5].into(), said[10] != 0))?.map(one)
}

// Headsets with a way of their own

fn asus_head(t: &dyn Talk) -> Option<Vec<Said>> {
    let about = |what: u8| ask(t, &[0xcc, 0x12, what], &|r| r[..3] == [0xcc, 0x12, what]);
    full(about(7)?[6].into(), about(8).is_some_and(|r| r[5] == 1)).map(one)
}

fn airoha(t: &dyn Talk) -> Option<Vec<Said>> {
    // The level is somewhere in a longer answer, after the question's own number.
    let find = |r: &[u8]| {
        let end = 3 + usize::from(r[1]).min(59);
        r[3..end].windows(9).find(|w| w[..2] == [0x05, 0x5d] && w[4..7] == [0xd6, 0x0c, 0]).map(|w| w[8])
    };
    let said = ask(t, &[6, 7, 0x80, 5, 0x5a, 3, 0, 0xd6, 0x0c, 0], &|r| r[0] == 7 && find(r).is_some())?;
    full(find(&said)?.into(), false).map(one)
}

fn quantum(t: &dyn Talk) -> Option<Vec<Said>> {
    t.set(&[0x88, 0, 0xdd, 1, 0, 1, 0, 2, 0, 0x0d, 0])?;
    let said = t.hear(&|r| r[0] == 0x86 && r[15] != 0)?;
    full((said[15] & 0x7f).into(), said[15] & 0x80 != 0).map(one)
}

fn quantum_first(t: &dyn Talk) -> Option<Vec<Said>> {
    t.get(0x68).filter(|r| r[..2] == [0x68, 1])?;
    full(t.get(0x49).filter(|r| r[0] == 0x49)?[1].into(), false).map(one)
}

fn jabra(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = ask(t, &[5, 4, 0, 1, 0x46, 0x12, 2], &|r| r[0] == 5 && r[5..7] == [0x12, 2])?;
    full(said[8].into(), said[7] & 1 != 0).map(one)
}

fn fractal(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = ask(t, &[2, 0xf1, 0x21], &|r| r[..3] == [2, 0xf1, 0x21])?;
    full(said[15].into(), said[23] != 0).map(one)
}

fn plain_head(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = ask(t, &[0x55, 0x65, 1], &|r| r[0] == 0x55)?;
    (said[3] != 0x1a).then(|| full(said[2].into(), said[3] == 3))?.map(one)
}

// Controllers. Most of them say it along with every press, so nothing has to be asked.

fn dualsense(t: &dyn Talk) -> Option<Vec<Said>> {
    // Over Bluetooth it only tells its level once a game or Steam has asked for everything.
    let (number, at) = if t.spot().hears == 64 { (1, 53) } else { (0x31, 54) };
    let said = t.hear(&|r| r[0] == number)?[at];
    match said >> 4 {
        2 => full(100, false),
        how @ (0 | 1) => full((u32::from(said & 15) * 10 + 5).min(100), how == 1),
        _ => None,
    }.map(one)
}

fn dualshock(t: &dyn Talk) -> Option<Vec<Said>> {
    let (number, at) = if t.spot().hears == 64 { (1, 30) } else { (0x11, 32) };
    let said = t.hear(&|r| r[0] == number)?[at];
    let (level, cable) = (u32::from(said & 15), said & 16 != 0);
    full((level * 10 + 5).min(100), cable && level < 11).map(one)
}

fn nintendo(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = t.hear(&|r| matches!(r[0], 0x21 | 0x30 | 0x31))?[2];
    full((u32::from(said >> 5).min(4) * 25).max(5), said & 16 != 0).map(one)
}

fn eightbitdo(t: &dyn Talk) -> Option<Vec<Said>> {
    let said = ask(t, &[0x81, 4, 0x21, 1, 0, 0, 6, 0], &|r| r[..6] == [2, 4, 4, 0, 0x21, 1])?[18];
    full((said & 0x7f).into(), said & 0x80 != 0).map(one)
}

fn flydigi(t: &dyn Talk, message: &[u8], step: u32) -> Option<Vec<Said>> {
    let said = ask(t, message, &|r| after(r, &[0x5a, 0xa5, 1]).is_some())?;
    full((u32::from(after(&said, &[0x5a, 0xa5, 1])?[8] & 15) * step).min(100), false).map(one)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// A device that answers one message with another.
    struct Fake {
        spot: Spot,
        answers: Vec<(Vec<u8>, Vec<u8>)>,
        said: RefCell<Vec<u8>>,
    }

    impl Fake {
        fn new(maker: u16, model: u16, answers: &[(&[u8], &[u8])]) -> Fake {
            Fake { spot: Spot { maker, model, ..Default::default() }, answers: answers.iter().map(|(a, b)| (a.to_vec(), b.to_vec())).collect(), said: RefCell::default() }
        }
    }

    impl Talk for Fake {
        fn spot(&self) -> &Spot { &self.spot }
        fn tell(&self, message: &[u8]) -> Option<()> {
            *self.said.borrow_mut() = self.answers.iter().find(|a| message.starts_with(&a.0)).map(|a| a.1.clone()).unwrap_or_default();
            Some(())
        }
        fn hear(&self, fits: &dyn Fn(&[u8]) -> bool) -> Option<Vec<u8>> {
            let mut said = self.said.borrow().clone();
            if said.is_empty() {
                return None;
            }
            said.resize(128, 0);
            fits(&said).then_some(said)
        }
        fn set(&self, message: &[u8]) -> Option<()> { self.tell(message) }
        fn get(&self, _: u8) -> Option<Vec<u8>> { self.hear(&|_| true) }
        fn wait(&self, _: u64) {}
    }

    fn level(way: fn(&dyn Talk) -> Option<Vec<Said>>, fake: &Fake) -> Option<(u8, bool)> {
        way(fake).and_then(|all| all.first().map(|s| (s.level, s.charging)))
    }

    #[test]
    fn known_answers_are_read_right() {
        // The Cloud III S answer with 0x27 is a real one that its makers' tools were seen to get.
        let cloud = |link| Fake::new(0x03f0, 0x06be, &[(&[0x0c, 2, 3, 1, 0, 2], &[0x0c, 2, 3, 1, 0, 2, link]), (&[0x0c, 2, 3, 1, 0, 6], &[0x0c, 2, 3, 1, 0, 6, 0x27])]);
        assert_eq!(level(cloud_3s, &cloud(2)), Some((39, false)));
        assert_eq!(level(cloud_3s, &cloud(1)), None);
        // And so are these of a SONiX keyboard, an AULA one and a Corsair mouse.
        assert_eq!(level(sonix, &Fake::new(0x05ac, 0x024f, &[(&[0, 0x20, 1], &[0, 0x20, 1, 0, 0x5c])])), Some((92, false)));
        let mut aa = [0u8; 33];
        (aa[1], aa[2], aa[26], aa[27]) = (0x55, 0x10, 80, 1);
        assert_eq!(level(sonix, &Fake::new(0x05ac, 0x024f, &[(&[0, 0xaa, 0x10, 0x18], &aa)])), Some((80, true)));
        let mut ask = [0u8; 20];
        (ask[0], ask[1], ask[2], ask[19]) = (0x13, 0x4a, 1, 0x5e);
        assert_eq!(level(aula, &Fake::new(0x3554, 0xfa09, &[(&ask, &[0x13, 0xca, 1, 0, 0, 64, 0x10])])), Some((64, true)));
        let mut ask = [0u8; 17];
        (ask[0], ask[1], ask[16]) = (8, 4, 0x49);
        assert_eq!(level(compx, &Fake::new(0x1b1c, 0x2b2a, &[(&ask, &[8, 4, 0, 0, 0, 2, 55, 1, 0x0f, 0x4d])])), Some((55, true)));
        assert_eq!(level(|t| aerox(t, 0xd2), &Fake::new(0x1038, 0x1852, &[(&[0, 0xd2], &[0, 0xd2, 0x80 | 15])])), Some((70, true)));
        assert_eq!(level(|t| aerox(t, 0xd2), &Fake::new(0x1038, 0x1852, &[(&[0, 0xd2], &[0, 0x40, 0xff])])), None);
    }

    #[test]
    fn razer_questions_have_the_right_check_byte() {
        let mut ask = [0u8; 91];
        (ask[2], ask[6], ask[7], ask[8], ask[89]) = (0x3f, 2, 7, 0x80, 0x85);
        let mouse = Fake::new(0x1532, 0x007d, &[(&ask, &[0, 2, 0x3f, 0, 0, 0, 2, 7, 0x80, 0, 128])]);
        assert_eq!(level(razer, &mouse), Some((50, false)));
        // The example in the headset tool this was learned from.
        let mut ask = [0u8; 64];
        (ask[0], ask[2], ask[6], ask[9], ask[10], ask[62]) = (2, 0x60, 4, 0x80, 0x21, 0xc7);
        assert_eq!(level(|t| razer_head(t, 0x80), &Fake::new(0x1532, 0x0565, &[(&ask, &[2, 2, 0x60, 0, 0, 0, 5, 0, 0x80, 0x80, 0x21, 1, 1, 77])])), Some((77, false)));
    }

    #[test]
    fn a_receiver_can_have_two_devices() {
        let fake = Fake::new(0x1b1c, 0x2b00, &[
            (&[0, 8, 2, 0x36], &[0, 0, 2, 0, 0b110]),
            (&[0, 9, 2, 0x0f], &[0, 1, 2, 0, 0xee, 2]), (&[0, 9, 2, 0x12], &[0, 1, 2, 0, 0xf1, 0x1b]),
            (&[0, 10, 2, 0x0f], &[0, 2, 2, 0, 0xe8, 3]), (&[0, 10, 2, 0x12], &[0, 2, 2, 0, 0xab, 0x1b]),
        ]);
        let spot = Spot { maker: 0x1b1c, model: 0x2b00, page: 0xff42, hears: 65, says: 65, ..Default::default() };
        let heard = rows(&spot).next().unwrap().ask(&fake).unwrap_or_default();
        assert_eq!(heard, [("Corsair M75 Wireless".into(), "mouse", 75, false), ("Corsair K100 Air".into(), "keys", 100, false)]);
    }

    #[test]
    fn nothing_else_is_ever_asked() {
        // A real Apple keyboard has the same maker number as AULA's receiver, and a cabled ROG mouse the same one as a wireless one.
        let apple = Spot { maker: 0x05ac, model: 0x024f, side: Some(1), page: 0xff00, hears: 64, says: 64, feature: 65, ..Default::default() };
        let asus = Spot { maker: 0x0b05, model: 0x1a1a, page: 0xff01, hears: 65, says: 65, name: "ROG Keris".into(), ..Default::default() };
        assert_eq!((rows(&apple).count(), rows(&asus).count(), rows(&Spot::default()).count()), (0, 0, 0));
        // Every answer, even an empty or full one, can be read without going past its end.
        for byte in [0, 1, 0x55, 0xff] {
            for row in ROWS {
                let (fake, mut spot) = (Fake::new(row.maker, 0, &[(&[], &[byte; 64])]), Spot::default());
                fake.tell(&[]);
                spot.hears = 64;
                row.ask(&fake).iter().flatten().for_each(|b| assert!((1..=100).contains(&b.2)));
            }
        }
    }

    #[test]
    fn a_cell_is_full_at_the_top_and_empty_at_the_bottom() {
        assert_eq!((volts(3000), volts(3820), volts(4200)), (0, 50, 100));
    }
}
