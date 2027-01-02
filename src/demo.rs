//! Sample data and pictures of every page, for checking the look without any real accounts.
//! `nova-desk --demo <folder>` writes one PNG per page and quits.
use crate::*;
use slint::{Color, ComponentHandle, Image, Model, ModelRc, SharedString, Timer, VecModel};
use std::{path::PathBuf, time::Duration};

fn list<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

fn fill(app: &App) {
    let person = |name: &str, tint: u32, state: &str| Person {
        name: name.into(),
        initial: name.chars().next().map(String::from).unwrap_or_default().into(),
        tint: Color::from_argb_encoded(0xff00_0000 | tint),
        speaking: state.contains("speaking"),
        muted: state.contains("muted"),
        deafened: state.contains("deafened"),
        has_face: false,
        face: Image::default(),
        small: Image::default(),
        me: state.contains("me"),
    };
    app.set_time("9:12 PM".into());
    app.set_people(list(vec![person("You", 0xb18de6, "me"), person("Maya", 0x5b8def, "speaking"), person("Leo", 0xe08a4f, "muted"), person("Sam", 0x58b57a, "deafened")]));
    app.set_looks(list(["Custom"].into_iter().chain(looks::LOOKS).map(Into::into).collect()));
    app.set_look(2);
    app.set_look_ready(true);
    app.set_look_changed(true);
    app.set_look_note("Some games with anti-cheat may not like Windhawk.".into());
    app.set_look_parts(list(looks::PIECES.iter().enumerate().map(|(i, p)| LookPart { name: p.name.into(), detail: p.what.into(), on: i < 5 }).collect()));
    app.set_call_name("General".into());
    app.set_call_time("12:04".into());
    app.set_call_seconds(724);
    app.set_call_ready(true);
    app.set_call_title("You are not in a call".into());
    app.set_call_hint("Join one in Discord and it shows up here".into());
    app.set_caller("Maya".into());
    app.set_caller_initial("M".into());
    app.set_notice(Notice { initial: "C".into(), tint: Color::from_argb_encoded(0xff58b57a), app: "Chat".into(), title: "Maya".into(), text: "you on tonight? we need one more for the squad and Leo is asleep again".into(), ..Default::default() });
    app.set_notice_apps(list(["Browser", "Chat", "Mail", "Phone"].iter().enumerate().map(|(i, name)| NoticeApp { initial: name[..1].into(), tint: Color::from_argb_encoded([0xff5b8def, 0xff58b57a, 0xffe08a4f, 0xffb18de6][i]), id: (*name).into(), name: (*name).into(), on: i % 2 == 1, ..Default::default() }).collect()));
    let demo_apps = |apps: &[(&str, &str)]| list(apps.iter().enumerate().map(|(i, (id, name))| ChatApp { id: (*id).into(), name: (*name).into(), initial: name[..1].into(), tint: Color::from_argb_encoded([0xff58b57a, 0xffe08a4f, 0xffb18de6, 0xff5b8def][i]), here: i != 2, on: i == 0, ..Default::default() }).collect());
    app.set_chats(demo_apps(&crate::chats::CHATS));
    app.set_helpers(demo_apps(&crate::chats::HELPERS));
    app.set_reminder("Call Mum".into());
    app.set_reminder_at("8:00 PM".into());
    app.set_jarvis_installed(true);
    app.set_asked("What's on my list today?".into());
    app.set_answer("Two things: call Mum at 8 and finish the slides.".into());
    app.set_has_song(true);
    app.set_song("Midnight City Lights".into());
    app.set_artist("The Example Band".into());
    app.set_playing(true);
    app.set_shuffle(true);
    app.set_song_part(0.42);
    app.set_song_at("1:33".into());
    app.set_song_length("3:41".into());
    app.set_up_next(list(vec![Track { title: "Paper Planes at Noon".into(), artist: "Lena Example".into() }, Track { title: "Slow River".into(), artist: "The Example Band, Another Band".into() }, Track { title: "A much longer title than there is room for".into(), artist: "Someone".into() }]));
    app.set_speakers(list(vec![Speaker { id: "a".into(), name: "This PC".into(), active: true }, Speaker { id: "b".into(), name: "Phone".into(), active: false }, Speaker { id: "c".into(), name: "Living Room".into(), active: false }]));
    app.set_lyric("And every window down the street is wide awake tonight".into());
    app.set_lyric_next("We could walk until the morning".into());
    app.set_lyric_part(0.62);
    app.set_lyrics_found(true);
    let mix = |n: &str, v| Mix { name: n.into(), value: v, has_icon: false, icon: Image::default() };
    app.set_mix(list(vec![mix("Master", 64.0), mix("Spotify", 40.0), mix("Discord", 100.0)]));
    app.set_levels(list(vec![0.7, 0.0, 0.45]));
    let task = |t: &str, at: &str, done| Task { text: t.into(), at: at.into(), done };
    app.set_tasks(list(vec![task("Finish the slides", "", false), task("Call Mum", "8:00 PM", false), task("Order a mouse pad", "", true)]));
    app.set_next_tasks(list(vec![task("Finish the slides", "", false), task("Call Mum", "8:00 PM", false)]));
    app.set_seconds(76_325.0);
    app.set_weekday("Friday".into());
    app.set_month("January".into());
    app.set_day("1".into());
    let clip = |t: &str, age: &str| ClipItem { text: t.into(), age: age.into(), copied: false };
    app.set_clips(list(vec![clip("https://slint.dev", "Now"), clip("Meeting moved to Thursday", "12 min"), clip("#8dbee6", "2 hr"), clip("Order number 1042", "3 hr"), clip("Milk, eggs, bread", "5 hr")]));
    let file = |n: &str, tint: u32| ShelfFile { name: n.into(), tint: Color::from_argb_encoded(tint), has_icon: false, icon: Image::default() };
    app.set_files(list(vec![file("slides.pdf", 0xffe06060), file("notes.txt", 0xff6090e0)]));
    let item = |n: &str, tint: u32| AppItem { name: n.into(), initial: n[..1].into(), tint: Color::from_argb_encoded(tint), has_icon: false, icon: Image::default(), id: n.into(), favorite: false };
    app.set_favorites(list(vec![item("Mail", 0xffe0727f), item("Photos", 0xffb18de6), item("Maps", 0xff4bb3c4)]));
    app.set_apps(list(vec![item("Notepad", 0xff5b8def), item("Paint", 0xffe08a4f), item("Calculator", 0xff58b57a), item("Spotify", 0xff1db954)]));
    let gauge = |id: &str, title: &str, detail: &str, base: f32, swing: f32| {
        let values: Vec<f32> = (0..gauge::KEEP).map(|i| base + swing * ((i as f32 * 0.35).sin() + (i as f32 * 1.3).sin() * 0.5)).collect();
        let (line, area) = gauge::graph(&values);
        Reading { id: id.into(), title: title.into(), detail: detail.into(), value: values[values.len() - 1] as i32, line: line.into(), area: area.into() }
    };
    let boxes = board::usual();
    show_board(app, &boxes);
    app.set_box_kinds(list(board::ALL.iter().map(|k| PillSwitch { id: k.id.into(), name: k.name.into(), detail: k.detail.into(), on: boxes.iter().any(|b| b.id == k.id) }).collect()));
    app.set_week_days(list(["S", "M", "T", "W", "T", "F", "S"].map(Into::into).to_vec()));
    app.set_month_start(5);
    let now = chrono::DateTime::parse_from_rfc3339("2027-01-01T21:12:05-05:00").unwrap();
    let place = |name: &str, zone: &str| { let s = zones::show(zone, now).unwrap(); City { name: name.into(), detail: s.detail.into(), time: s.time.into(), seconds: s.seconds, day: s.day, zone: zone.into() } };
    app.set_places(list(vec![place("London", "Europe/London"), place("Tokyo", "Asia/Tokyo"), place("Los Angeles", "America/Los_Angeles"), place("Cairo", "Africa/Cairo"), place("Sydney", "Australia/Sydney")]));
    app.set_gauges(list(vec![gauge("cpu", "Processor", "Example Core 7 1234", 30.0, 14.0), gauge("ram", "Memory", "9.8 of 16 GB", 61.0, 2.0), gauge("gpu", "Graphics card", "Example Graphics 4000", 55.0, 22.0), gauge("vram", "Video memory", "3.4 of 8 GB", 42.0, 4.0)]));
    let game = |n: &str, d: &str, tint: u32| Game { name: n.into(), detail: d.into(), tint: Color::from_argb_encoded(tint), has_cover: false, cover: Image::default(), starting: false, id: 0, hidden: false };
    app.set_any_games(true);
    app.set_games(list(vec![game("Example Game", "42 hours", 0xff44617b), game("Other Game", "7 hours", 0xff7b4461), game("Third Game", "63 minutes played", 0xff4b7b44), game("Fourth Game", "Installed", 0xff7b6a44), game("Fifth Game", "Installed", 0xff44757b)]));
    app.set_recent_games(app.get_games());
    let screen = |n: &str, s: &str, w, t| Display { name: n.into(), size: s.into(), wide: w, tall: t };
    app.set_displays(list(vec![screen("Big screen", "2560 x 1440", 80.0, 45.0), screen("Side screen", "1920 x 1080", 60.0, 34.0), screen("Laptop", "1920 x 1200", 60.0, 38.0)]));
    app.set_binds(list(crate::keys::ALL.iter().enumerate().map(|(i, b)| Bind { id: b.0.into(), name: b.1.into(), keys: b.2.into(), caps: list(b.2.split(" + ").map(Into::into).collect()), changed: i == 1, on: i != 3 }).collect()));
    app.set_pills(list(pills::ALL.iter().map(|(id, name, detail)| PillSwitch { id: (*id).into(), name: (*name).into(), detail: (*detail).into(), on: *id != "num" }).collect()));
    app.set_widgets(list(bar::ALL.iter().map(|(id, name, detail)| PillSwitch { id: (*id).into(), name: (*name).into(), detail: (*detail).into(), on: *id != "todo" }).collect()));
    app.set_drives(list(vec![Drive { name: "C:".into(), free: "296 GB".into(), detail: "296 GB free of 931 GB".into(), part: 0.68 }, Drive { name: "D:".into(), free: "88 GB".into(), detail: "88 GB free of 1.8 TB".into(), part: 0.95 }]));
    app.set_batteries(list(vec![battery("Wireless Mouse", "mouse", 95, false), battery("Headset", "head", 41, true), battery("Controller", "pad", 14, false)]));
    app.set_timer_left("18:42".into());
    app.set_timer_part(0.75);
    app.set_batteries_off(list(vec![battery("Earbuds", "head", 72, false)]));
    app.set_bind_name("Mute".into());
    app.set_version(VERSION.into());
    app.set_notes(plain(NOTES).into());
    app.set_update_text("Nova Desk is up to date".into());
    app.set_installed_in("Documents\\Nova-Desk".into());
}

fn battery(name: &str, kind: &str, level: i32, charging: bool) -> Battery {
    Battery { name: name.into(), kind: kind.into(), level, charging }
}

fn show_board(app: &App, boxes: &[board::Spot]) {
    app.set_board_rows(board::rows(boxes));
    app.set_boxes(list(boxes.iter().map(|b| {
        let name = board::ALL.iter().find(|k| k.id == b.id).map_or("", |k| k.name);
        BoardBox { id: b.id.as_str().into(), name: name.into(), x: b.x, y: b.y, w: b.w, h: b.h, from_x: b.x, from_y: b.y }
    }).collect()));
}

fn save(window: &slint::Window, path: PathBuf) {
    let Ok(shot) = window.take_snapshot() else { return eprintln!("no picture for {}", path.display()) };
    // A flat backdrop, so the transparent part of the notch window is easy to judge.
    let mut out = Vec::with_capacity((shot.width() * shot.height() * 4) as usize);
    for p in shot.as_slice() {
        let under = |c: u8, back: u32| ((c as u32 * p.a as u32 + back * (255 - p.a as u32)) / 255) as u8;
        out.extend([under(p.r, 0x9a), under(p.g, 0xa6), under(p.b, 0xb4), 255]);
    }
    let size = (shot.width(), shot.height());
    if let Err(e) = image::save_buffer(&path, &out, size.0, size.1, image::ColorType::Rgba8) {
        eprintln!("{e}");
    }
}

/// Each step is `window:what:extras`, e.g. `notch:music` or `desk:alerts:theme=1`.
pub fn run(folder: PathBuf, steps: Vec<String>) -> Result<(), slint::PlatformError> {
    let notch = NotchWindow::new()?;
    if std::env::var_os("NO_FONTS").is_none() { crate::fonts::add(); }
    let desk = DeskWindow::new()?;
    fill(&notch.global::<App>());
    fill(&desk.global::<App>());
    let (strip, card) = (StripWindow::new()?, CardWindow::new()?);
    fill(&strip.global::<App>());
    fill(&card.global::<App>());
    strip.show()?;
    card.show()?;
    notch.show()?;
    desk.show()?;
    let steps: Vec<String> = if steps.is_empty() {
        let pages = "rest home clock ring note due discord music vol focus todo clip files apps pc quick steam";
        let panels = "notch board widgets alerts keys theme looks links general updates";
        pages.split(' ').map(|p| format!("notch:{p}:jarvis,call")).chain("music cpu gpu disk battery timer todo".split(' ').map(|c| format!("card:{c}"))).chain(["strip:all".into()]).chain(panels.split(' ').map(|p| format!("desk:{p}"))).collect()
    } else {
        steps
    };
    let (n, d, st, ca) = (notch.clone_strong(), desk.clone_strong(), strip.clone_strong(), card.clone_strong());
    let mut at = 0;
    let mut posed = false;
    let timer = Timer::default();
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(900), move || {
        let Some(step) = steps.get(at) else { return slint::quit_event_loop().unwrap_or(()) };
        let mut parts = step.split(':');
        let (window, what, extras) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        if posed {
            let name = step.replace([':', ',', '='], "-") + ".png";
            save(match window { "desk" => d.window(), "strip" => st.window(), "card" => ca.window(), _ => n.window() }, folder.join(name));
            at += 1;
            posed = false;
            return;
        }
        let has = |k: &str| extras.split(',').any(|e| e == k);
        let number = |k: &str| extras.split(',').find_map(|e| e.strip_prefix(k)?.strip_prefix('=')?.parse::<i32>().ok());
        for app in [n.global::<App>(), d.global::<App>(), st.global(), ca.global()] {
            // `board=games.2.2+pc.2.1`: only these boxes, in these sizes.
            let asked = extras.split(',').find_map(|e| e.strip_prefix("board=")).map(|all| all.split('+').fold(Vec::new(), |out, one| {
                let (id, w, h) = { let mut p = one.split('.'); (p.next().unwrap_or(""), p.next().and_then(|n| n.parse().ok()).unwrap_or(1.0), p.next().and_then(|n| n.parse().ok()).unwrap_or(1.0)) };
                board::sized(&board::flipped(&out, id), id, w, h)
            }));
            show_board(&app, &asked.unwrap_or_else(board::usual));
            if has("noplaces") { app.set_places(list(Vec::new())); }
            app.set_notices_blocked(has("blocked"));
            if has("ours") { app.set_notice(Notice { app: "Screen recorder".into(), title: "Recording saved".into(), text: "Recording 2027-01-01 21.30.12. Click to watch it.".into(), ours: true, ..app.get_notice() }); }
            if has("short") { app.set_notice(Notice { text: "you on tonight?".into(), ..app.get_notice() }); }
            if has("chat") { app.set_notice(Notice { app: "Discord".into(), title: "Maya".into(), initial: "M".into(), chat: true, ..app.get_notice() }); }
            app.set_running(list(["Blockcraft 1.21", "Web Browser", "Photo Editor"].iter().enumerate().map(|(i, n)| AppItem { name: (*n).into(), initial: n[..1].into(), tint: Color::from_argb_encoded([0xff58b57a, 0xff5b8def, 0xffe08a4f][i]), ..Default::default() }).collect()));
            app.set_drop_step(number("step").unwrap_or(0));
            app.set_drop_over(number("over").unwrap_or(-1));
            app.set_drop_name("holiday.mov".into());
            app.set_drop_kinds(list(if has("zip") { Vec::new() } else { vec!["MP4".into(), "MP3".into()] }));
            app.set_drop_part(0.4);
            let pill = extras.split(',').find_map(|e| pills::Seen::sample(e.strip_prefix("pill=")?)).map(|seen| { let w = seen.words(); Pill { id: seen.id().into(), name: w.name.into(), state: w.state.into(), on: w.on && !has("gone"), part: number("part").map_or(w.part, |p| p as f32 / 100.0), kind: "mouse".into() } });
            app.set_popped(pill.is_some());
            app.set_pill(pill.unwrap_or_default());
            let (corner, half) = (number("corner").unwrap_or(0), 3.19 * number("big").unwrap_or(100) as f32 + if number("shape").unwrap_or(0) > 0 { 12.0 } else { 0.0 });
            app.set_corner(corner);
            app.set_edge_left(520.0 - half);
            app.set_edge_right(520.0 + half);
            app.set_look(if has("none") { 0 } else { 2 });
            app.set_look_ready(!has("fresh"));
            if has("fresh") { app.set_look_note("This also installs Windhawk, the free app that does the restyling. Some games with anti-cheat may not like it.".into()); }
            app.set_jarvis_open(has("jarvis"));
            app.set_jarvis_ready(!has("noplugin"));
            app.set_jarvis_installed(!has("nojarvis"));
            app.set_in_call(has("call"));
            app.set_call_seconds(number("talked").unwrap_or(724));
            if has("fancy") {
                // Names out of letters that the usual font doesn't have.
                let names = ["✦)'.𝖚𝖓𝖐𝖓𝖔𝖜𝖓", "★𝓐𝓵𝓮𝔁★", "ᴍᴀʏᴀ ツ", "꧁Leo꧂", "山田 さん"];
                app.set_people(list(names.iter().map(|n| Person { name: (*n).into(), ..app.get_people().row_data(1).unwrap_or_default() }).collect()));
            }
            if has("connect") {
                app.set_call_ready(false);
                app.set_call_ask(true);
                app.set_call_title("Connect Discord".into());
                app.set_call_hint("See your calls, and mute or leave from here".into());
            }
            app.set_rec_step(number("rec").unwrap_or(0));
            app.set_rec_what(number("what").unwrap_or(0));
            app.set_rec_time("1:24".into());
            app.set_rec_size(if has("size") || number("rec") >= Some(3) { "1280 × 720" } else { "" }.into());
            // `devices=2`: how many batteries there are.
            if let Some(count) = extras.split(',').find_map(|e| e.strip_prefix("devices=")?.parse::<usize>().ok()) {
                let four = [battery("Headset", "head", 34, false), battery("Keyboard", "keys", 100, false), battery("Wireless Mouse", "mouse", 66, false), battery("Controller", "pad", 14, false)];
                app.set_batteries(list(four.into_iter().take(count).collect()));
            }
            // `cover`: a picture with fine lines, to see if scaling skips any. `emoji`: a message with some.
            app.set_has_cover(has("cover"));
            if has("cover") {
                let mut lines = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(300, 300);
                for (i, p) in lines.make_mut_slice().iter_mut().enumerate() {
                    let (x, y) = (i % 300, i / 300);
                    *p = if (x + y) % 12 < 3 { slint::Rgb8Pixel::new(255, 255, 255) } else { slint::Rgb8Pixel::new(40, (x * 255 / 300) as u8, (y * 255 / 300) as u8) };
                }
                app.set_cover(Image::from_rgb8(lines));
                let [one, two] = if has("pale") { [0xff999999, 0xff8c8c8c] } else { [0xff283c99, 0xff289950] }.map(Color::from_argb_encoded);
                app.set_cover_one(one);
                app.set_cover_two(two);
            }
            if has("emoji") {
                app.set_notice(Notice { text: "ok 😂🔥 see you ❤️ 日本語 مرحبا".into(), ..app.get_notice() });
            }
            app.set_mic_off(has("micoff"));
            app.set_timer_on(has("timer"));
            app.set_lyrics_found(!has("nowords"));
            app.set_bind_open(has("dialog"));
            app.set_loading(has("loading"));
            app.set_bind_error(if has("error") { "Alt + N is already used for Open or close the notch." } else { "" }.into());
            app.set_muted(has("muted") || has("deafened"));
            app.set_deafened(has("deafened"));
            app.set_sharing(has("sharing"));
            app.set_music_list(if has("queue") { "queue" } else if has("speakers") { "devices" } else { "" }.into());
            for set in [App::set_spotify_ready, App::set_song_spotify, App::set_spotify_now, App::set_liked] {
                set(&app, has("spotify"));
            }
        }
        for settings in [n.global::<Settings>(), d.global::<Settings>(), st.global(), ca.global()] {
            settings.set_beta(has("beta"));
            settings.set_battery_names(has("names"));
            settings.set_lyrics(has("lyrics") || has("nowords"));
            settings.set_notices(number("notices").unwrap_or(0));
            settings.set_shape(number("shape").unwrap_or(0));
            settings.set_big(number("big").unwrap_or(100) as f32);
            settings.set_small(number("small").unwrap_or(100) as f32);
        }
        for theme in [n.global::<Theme>(), d.global::<Theme>(), st.global(), ca.global()] {
            theme.invoke_pick(number("theme").unwrap_or(2));
        }
        let what: SharedString = what.into();
        if window == "strip" {
            // Every widget on a made-up taskbar with its buttons in the middle.
            let wide: Vec<_> = bar::ALL.iter().map(|w| (bar::width(w.0, 3, has("names")), None)).collect();
            let spots = bar::lay(&wide, &bar::gaps(1920.0, &[(900.0, 1100.0), (1502.0, 1920.0)]));
            let mut all: Vec<_> = bar::ALL.iter().zip(&wide).zip(spots).filter_map(|((w, (wide, _)), x)| Some(Capsule { id: w.0.into(), x: x?, wide: *wide, held: false, spot: x? })).collect();
            if let Some(x) = number("drag") {
                // The first one is held here.
                let gaps = bar::gaps(1920.0, &[(900.0, 1100.0), (1502.0, 1920.0)]);
                let (spot, moved) = bar::land(x as f32, all[0].wide, &all[1..].iter().map(|c| (c.x, c.wide)).collect::<Vec<_>>(), &gaps);
                (all[0].x, all[0].spot, all[0].held) = (x as f32, spot, true);
                all[1..].iter_mut().zip(moved).for_each(|(c, x)| c.x = x);
            }
            st.global::<App>().set_capsules(list(all));
        } else if window == "card" {
            ca.global::<App>().set_card(what);
            ca.window().set_size(slint::LogicalSize::new(321.0, ca.get_need() + 10.0));
            ca.set_open(true);
        } else if window == "desk" { d.global::<App>().set_panel(what) } else { n.global::<App>().set_view(what) }
        posed = true;
    });
    slint::run_event_loop()
}
