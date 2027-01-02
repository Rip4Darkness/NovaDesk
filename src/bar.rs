//! Where the widgets go on the taskbar. Lengths are in the interface's own units, from the taskbar's left edge.

/// Id, name and what it shows, in the order they are listed.
pub const ALL: [(&str, &str, &str); 8] = [
    ("music", "Music", "What is playing, with a pause button"),
    ("cpu", "Processor", "How busy it is"),
    ("ram", "Memory", "How much is in use"),
    ("gpu", "Graphics card", "How busy it is"),
    ("disk", "Storage", "Free space on your Windows drive"),
    ("battery", "Batteries", "Your wireless mouse, headset, controller and more"),
    ("timer", "Focus timer", "The time that is left"),
    ("todo", "To-do", "The next thing on your list"),
];

/// Kept free beside the taskbar's own buttons, because some taskbar mods make them grow under the mouse.
const AWAY: f32 = 14.0;
const BETWEEN: f32 = 6.0;
/// Most devices the battery widget shows at once. Its card lists all of them.
pub const DEVICES: usize = 4;

pub fn width(id: &str, batteries: usize, named: bool) -> f32 {
    match id {
        "music" => 200.0,
        "todo" => 190.0,
        "disk" => 138.0,
        "timer" => 92.0,
        "battery" if batteries == 0 => 40.0,
        "battery" => 12.0 + batteries.min(DEVICES) as f32 * if named { 156.0 } else { 68.0 },
        _ => 88.0,
    }
}

/// The free parts of a taskbar this wide, given what is already on it.
pub fn gaps(wide: f32, taken: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut taken = taken.to_vec();
    taken.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut out, mut from) = (Vec::new(), BETWEEN);
    for (left, right) in taken {
        if left - AWAY > from {
            out.push((from, left - AWAY));
        }
        from = from.max(right + AWAY);
    }
    if wide - BETWEEN > from {
        out.push((from, wide - BETWEEN));
    }
    out
}

/// Finds a place for each widget, given its width and where the person put it. They get the free spot nearest to that.
/// The ones that were never moved line up in the widest gap. None: no room left for it.
pub fn lay(widgets: &[(f32, Option<f32>)], gaps: &[(f32, f32)]) -> Vec<Option<f32>> {
    let mut free = gaps.to_vec();
    let start = gaps.iter().max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0))).map_or(0.0, |g| g.0);
    let mut out = vec![None; widgets.len()];
    let placed = (0..widgets.len()).filter(|i| widgets[*i].1.is_some());
    for i in placed.chain((0..widgets.len()).filter(|i| widgets[*i].1.is_none())) {
        let (wide, want) = (widgets[i].0, widgets[i].1.unwrap_or(start));
        let near = free.iter().enumerate().filter(|(_, g)| g.1 - g.0 >= wide).map(|(at, g)| (at, want.clamp(g.0, g.1 - wide)))
            .min_by(|a, b| (a.1 - want).abs().total_cmp(&(b.1 - want).abs()));
        if let Some((at, x)) = near {
            let gap = free.remove(at);
            free.extend([(gap.0, x - BETWEEN), (x + wide + BETWEEN, gap.1)]);
            out[i] = Some(x);
        }
    }
    out
}

/// "296 GB", or "1.2 TB".
pub fn size(bytes: u64) -> String {
    let gb = bytes as f64 / (1u64 << 30) as f64;
    if gb >= 1000.0 { format!("{:.1} TB", gb / 1024.0) } else { format!("{gb:.0} GB") }
}

/// What kind of device this is, for its icon. The name says more than Windows does.
pub fn kind(name: &str) -> &'static str {
    let name = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    // "Microphone" and "headphones" have a phone in them.
    if has(&["microphone"]) { return "mic" }
    if has(&["headphone"]) { return "head" }
    if has(&["controller", "gamepad", "dualsense", "dualshock", "joy-con"]) { "pad" }
    else if has(&["keyboard", "keys", "keychron"]) { "keys" }
    else if has(&["mouse", "versa pro", "superlight", "deathadder", "viper", "mx master", "trackball"]) { "mouse" }
    else if has(&["headset", "earbuds", "buds", "airpods", "cloud", "arctis", "wh-", "wf-", "hands-free", "stereo"]) && !has(&["flip", "phone", "galaxy s", "pixel"]) { "head" }
    else if has(&["phone", "flip", "fold", "galaxy", "pixel"]) { "phone" }
    else { "battery" }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A centred taskbar: twelve buttons in the middle and the clock at the right.
    fn centred() -> Vec<(f32, f32)> {
        gaps(1920.0, &[(1502.0, 1920.0), (645.0, 1265.0)])
    }

    #[test]
    fn free_space_keeps_away_from_buttons() {
        assert_eq!(centred(), [(6.0, 631.0), (1279.0, 1488.0)]);
        assert_eq!(gaps(800.0, &[(0.0, 800.0)]), []);
    }

    #[test]
    fn widgets_line_up_and_the_last_ones_are_left_out() {
        assert_eq!(lay(&[(200.0, None), (88.0, None)], &centred()), [Some(6.0), Some(212.0)]);
        assert_eq!(lay(&[(600.0, None), (200.0, None), (100.0, None)], &centred()), [Some(6.0), Some(1279.0), None]);
    }

    #[test]
    fn a_moved_widget_stays_as_close_as_it_can() {
        assert_eq!(lay(&[(88.0, Some(300.0))], &centred()), [Some(300.0)]);
        assert_eq!(lay(&[(88.0, Some(700.0))], &centred()), [Some(543.0)], "buttons have grown over its place");
        assert_eq!(lay(&[(88.0, Some(300.0)), (88.0, Some(320.0))], &centred()), [Some(300.0), Some(394.0)], "two never overlap");
        assert_eq!(lay(&[(88.0, None), (88.0, Some(6.0))], &centred()), [Some(100.0), Some(6.0)]);
    }

    #[test]
    fn devices_get_their_icon() {
        for (name, icon) in [("Xbox Wireless Controller", "pad"), ("MSI VERSA PRO WIRELESS", "mouse"), ("Z Flip 7 Hands-Free HF", "phone"), ("HyperX Cloud III S Wireless", "head"), ("WH-1000XM4", "head"), ("Thing", "battery"), ("Razer Blackshark V2 Headphones", "head"), ("fifine Microphone", "mic")] {
            assert_eq!(kind(name), icon, "{name}");
        }
    }

    #[test]
    fn sizes_are_short() {
        assert_eq!((size(296 << 30), size(1229 << 30)), ("296 GB".into(), "1.2 TB".into()));
    }
}
