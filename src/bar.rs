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
        "battery" => 10.0 + batteries.min(DEVICES) as f32 * if named { 123.0 } else { 35.0 },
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
    let near = lay_near(widgets, gaps);
    let lost = |all: &[Option<f32>]| all.iter().filter(|x| x.is_none()).count();
    if lost(&near) == 0 {
        return near;
    }
    // The space between them can add up to enough, so close together before one has to go.
    let mut order: Vec<usize> = (0..widgets.len()).collect();
    order.sort_by(|a, b| widgets[*a].1.unwrap_or(f32::MAX).total_cmp(&widgets[*b].1.unwrap_or(f32::MAX)));
    let (mut free, mut close) = (gaps.to_vec(), vec![None; widgets.len()]);
    for i in order {
        if let Some(gap) = free.iter_mut().find(|g| g.1 - g.0 > widgets[i].0 - 0.5) {
            close[i] = Some(gap.0);
            gap.0 += widgets[i].0 + BETWEEN;
        }
    }
    if lost(&close) < lost(&near) { close } else { near }
}

fn lay_near(widgets: &[(f32, Option<f32>)], gaps: &[(f32, f32)]) -> Vec<Option<f32>> {
    let mut free = gaps.to_vec();
    let start = gaps.iter().max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0))).map_or(0.0, |g| g.0);
    let mut out = vec![None; widgets.len()];
    let placed = (0..widgets.len()).filter(|i| widgets[*i].1.is_some());
    for i in placed.chain((0..widgets.len()).filter(|i| widgets[*i].1.is_none())) {
        let (wide, want) = (widgets[i].0, widgets[i].1.unwrap_or(start));
        let near = free.iter().enumerate().filter(|(_, g)| g.1 - g.0 > wide - 0.5).map(|(at, g)| (at, want.clamp(g.0, (g.1 - wide).max(g.0))))
            .min_by(|a, b| (a.1 - want).abs().total_cmp(&(b.1 - want).abs()));
        if let Some((at, x)) = near {
            let gap = free.remove(at);
            free.extend([(gap.0, x - BETWEEN), (x + wide + BETWEEN, gap.1)]);
            out[i] = Some(x);
        }
    }
    out
}

/// Where a widget lands if it is let go at `x`, and where the others go to make room for it. Each of them is a left edge
/// and a width. They only move if they are in the way, and pass to the other side once its middle has gone past theirs.
pub fn land(x: f32, wide: f32, others: &[(f32, f32)], gaps: &[(f32, f32)]) -> (f32, Vec<f32>) {
    let middle = |(x, wide): (f32, f32)| x + wide / 2.0;
    let best = gaps.iter().filter_map(|gap| {
        let mut here: Vec<usize> = (0..others.len()).filter(|i| (gap.0..gap.1).contains(&middle(others[*i]))).collect();
        here.sort_by(|a, b| others[*a].0.total_cmp(&others[*b].0));
        let after = here.iter().position(|i| middle(others[*i]) > middle((x, wide))).unwrap_or(here.len());
        let room = |some: &[usize]| some.iter().map(|i| others[*i].1 + BETWEEN).sum::<f32>();
        let (least, most) = (gap.0 + room(&here[..after]), gap.1 - wide - room(&here[after..]));
        (most > least - 0.5).then(|| (x.clamp(least, most.max(least)), *gap, here, after))
    }).min_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs()));
    let mut out: Vec<f32> = others.iter().map(|o| o.0).collect();
    let Some((spot, gap, here, after)) = best else { return (x, out) };
    let (left, right) = here.split_at(after);
    let mut edge = spot - BETWEEN;
    for i in left.iter().rev() {
        out[*i] = out[*i].min(edge - others[*i].1);
        edge = out[*i] - BETWEEN;
    }
    // Pushed against the end of the gap, they close up instead.
    let mut edge = gap.0;
    for i in left {
        out[*i] = out[*i].max(edge);
        edge = out[*i] + others[*i].1 + BETWEEN;
    }
    let mut edge = spot + wide + BETWEEN;
    for i in right {
        out[*i] = out[*i].max(edge);
        edge = out[*i] + others[*i].1 + BETWEEN;
    }
    let mut edge = gap.1;
    for i in right.iter().rev() {
        out[*i] = out[*i].min(edge - others[*i].1);
        edge = out[*i] - BETWEEN;
    }
    (spot, out)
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
    fn widgets_close_up_before_one_is_left_out() {
        let gap = [(0.0, 200.0)];
        // 60 on either side is no use to one of 80, but together there is enough.
        assert_eq!(lay(&[(70.0, Some(65.0)), (80.0, None)], &gap), [Some(0.0), Some(76.0)]);
        assert_eq!(lay(&[(70.0, Some(65.0)), (150.0, None)], &gap), [Some(65.0), None]);
    }

    #[test]
    fn others_make_room_for_the_one_being_dragged() {
        let gap = [(0.0, 306.0)];
        // Far from it, nothing moves.
        assert_eq!(land(200.0, 50.0, &[(20.0, 50.0)], &gap), (200.0, vec![20.0]));
        // In front of its middle it goes right, past its middle it goes left.
        assert_eq!(land(80.0, 50.0, &[(100.0, 50.0)], &gap), (80.0, vec![136.0]));
        assert_eq!(land(110.0, 50.0, &[(100.0, 50.0)], &gap), (110.0, vec![54.0]));
        // One that is pushed pushes the next one.
        assert_eq!(land(80.0, 50.0, &[(100.0, 50.0), (160.0, 50.0)], &gap), (80.0, vec![136.0, 192.0]));
        // Against the end, all of them still fit.
        assert_eq!(land(240.0, 50.0, &[(250.0, 50.0)], &gap), (200.0, vec![256.0]));
        assert_eq!(land(5.0, 50.0, &[(0.0, 50.0)], &gap), (56.0, vec![0.0]));
        // Over the buttons it lands beside them, and never in a gap that has no room for it.
        assert_eq!(land(700.0, 88.0, &[], &centred()), (543.0, vec![]));
        assert_eq!(land(40.0, 50.0, &[(6.0, 90.0)], &[(0.0, 100.0), (200.0, 300.0)]), (200.0, vec![6.0]));
    }

    #[test]
    fn what_was_shown_while_dragging_is_what_it_becomes() {
        let (spot, others) = land(150.3, 88.0, &[(6.0, 88.1), (100.1, 88.0), (194.2, 123.0)], &centred());
        let all = [(88.1, Some(others[0])), (88.0, Some(others[1])), (88.0, Some(spot)), (123.0, Some(others[2]))];
        for (now, then) in lay(&all, &centred()).iter().zip(all) {
            assert!((now.unwrap() - then.1.unwrap()).abs() < 0.01);
        }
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
