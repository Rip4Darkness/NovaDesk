//! The widgets on the taskbar. They are drawn in a window of their own that lies over the taskbar, and every click
//! that isn't on a widget goes through to what is underneath.
use super::*;
use crate::{bar, win::{battery::Battery as Charge, overlay::Fullscreen, taskbar::{self, Found, Moves, Seen}}};

/// What the notice about hidden widgets is from. A click on it opens their settings.
pub const HIDDEN: &str = "Taskbar widgets";

#[derive(Default)]
pub struct Strip {
    /// Where the taskbar is and what is on it, from the last time all of it could be seen.
    found: Found,
    eyes: Option<Sender<bool>>,
    /// The taskbar can be seen now, and all of it.
    up: bool,
    full: bool,
    /// Tells when this taskbar moves.
    moves: Option<(HWND, Option<Moves>)>,
    /// What was in front before the open card needed the taskbar there.
    before: Option<HWND>,
    /// The scale the widgets were last laid out for.
    scale: f32,
    /// What the worker was last asked to read.
    told: Vec<String>,
    /// Id, left edge and width of each widget that has a place.
    places: Vec<(&'static str, f32, f32)>,
    /// The widget being dragged, and how far from its left edge it is held, in the screen's pixels.
    held: Option<(String, i32)>,
    batteries: usize,
    /// The window whose effects from other apps were already taken off.
    cleared: HWND,
    card_cleared: HWND,
    /// The widgets there is no room for, and the ones the person knows that about. None until it was looked at once.
    missing: Vec<&'static str>,
    missed: Option<Vec<&'static str>>,
}

fn inside(area: RECT, (x, y): (i32, i32)) -> bool {
    (area.left..area.right).contains(&x) && (area.top..area.bottom).contains(&y)
}

fn area(window: &slint::Window) -> RECT {
    let (at, size) = (window.position(), window.size());
    RECT { left: at.x, top: at.y, right: at.x + size.width as i32, bottom: at.y + size.height as i32 }
}

impl Nova {
    pub(super) fn each_strip(&self, act: impl Fn(App<'_>)) {
        if let Some(strip) = self.strip.get() { act(strip.global()); }
        if let Some(card) = self.card() { act(card.global()); }
    }

    /// Gives a window that was made later everything the others already know.
    pub(super) fn fill(self: &Rc<Self>, app: App<'_>, theme: Theme<'_>) {
        theme.invoke_begin(self.s.borrow().data.theme);
        copy_app(&self.app(), &app);
        self.connect(&app);
    }

    fn make_strip(self: &Rc<Self>) -> Option<&StripWindow> {
        if self.strip.get().is_none() {
            let strip = StripWindow::new().ok()?;
            strip.window().on_close_requested(|| CloseRequestResponse::KeepWindowShown);
            self.fill(strip.global(), strip.global());
            let _ = self.strip.set(strip);
            self.apply();
            self.s.borrow_mut().strip.eyes = Some(taskbar::watch(|found| on_ui(|n| {
                n.s.borrow_mut().strip.found = found;
                n.lay_strip();
            })));
        }
        self.strip.get()
    }

    /// Runs with every tick of the app. True while it has to run often, because the mouse is close.
    pub(super) fn tend_strip(self: &Rc<Self>, front: HWND, full: &Fullscreen) -> bool {
        // Still in beta, so they wait for that switch.
        let wanted = { let s = self.s.borrow(); s.data.beta && !s.data.widgets.is_empty() };
        if !wanted && self.strip.get().is_none() {
            return false;
        }
        let Some(strip) = self.make_strip() else { return false };
        let below = taskbar::window().filter(|b| wanted && !(full.covered && taskbar::covered_by(front, *b)));
        let seen = below.and_then(taskbar::seen);
        let (up, full, card) = (seen.is_some(), seen.is_some_and(|b| b.slid == 0), strip.global::<App>().get_card());
        {
            let s = &mut *self.s.borrow_mut();
            // Another one after Explorer was restarted.
            if s.strip.moves.as_ref().map(|m| m.0) != below {
                s.strip.moves = None;
                s.strip.moves = below.map(|b| (b, taskbar::moves(b, || on_ui(|n| { n.slide(); }))));
            }
            s.strip.up = up;
            if std::mem::replace(&mut s.strip.full, full) != full && let Some(eyes) = &s.strip.eyes {
                let _ = eyes.send(full);
            }
            // Nothing is read for widgets nobody can see.
            let read: Vec<String> = if up { s.data.widgets.iter().cloned().collect() } else { Some(card.to_string()).filter(|c| !c.is_empty()).into_iter().collect() };
            if s.strip.told != read {
                s.strip.told = read.clone();
                let _ = self.ask.send(Ask::Widgets(read));
            }
        }
        let mouse = overlay::cursor();
        let ready = self.slide();
        let mut over = false;
        if let Some(bar) = ready {
            if let Some(hwnd) = overlay::handle(strip.window()) {
                let scale = strip.window().scale_factor();
                over = {
                    let s = self.s.borrow();
                    let at = (mouse.0 - bar.left) as f32 / scale;
                    s.strip.held.is_some() || (inside(bar, mouse) && s.strip.places.iter().any(|(_, x, wide)| (*x..*x + wide).contains(&at)))
                };
                overlay::style(hwnd, !over, false);
                if std::mem::replace(&mut self.s.borrow_mut().strip.cleared, hwnd) != hwnd {
                    overlay::clear_effects(hwnd);
                }
                if below.is_some_and(|b| taskbar::in_front_of(b, hwnd)) {
                    overlay::raise(hwnd);
                }
                if self.s.borrow().strip.scale != scale {
                    self.lay_strip();
                }
            }
        }

        let open = !card.is_empty();
        if open && overlay::pressing() && !over && !self.card().is_some_and(|c| inside(area(c.window()), mouse)) {
            // The click already put something else in front.
            self.s.borrow_mut().strip.before = None;
            self.open_card("");
        } else if open && self.card().is_some_and(|c| c.global::<App>().get_card() == card) && let Some(place) = { let s = self.s.borrow(); s.strip.places.iter().find(|p| card == p.0).copied() } {
            self.place_card(place);
        }
        open || ready.is_some_and(|b| inside(b, mouse))
    }

    /// Moves the widgets along with the taskbar. Their window never leaves the taskbar's own place on the display, only what
    /// is in it moves, or it would end up on the display below and take on its scale.
    fn slide(&self) -> Option<RECT> {
        let strip = self.strip.get()?;
        let wanted = { let s = self.s.borrow(); s.data.beta && !s.strip.places.is_empty() && s.strip.moves.is_some() };
        let front = overlay::in_front();
        let hidden = |b: &HWND| overlay::fullscreen(front).covered && taskbar::covered_by(front, *b);
        let seen = taskbar::window().filter(|b| wanted && !hidden(b)).and_then(taskbar::seen).filter(|b| b.home == self.s.borrow().strip.found.bar);
        let Some(Seen { home, slid }) = seen else {
            if let Some(hwnd) = overlay::handle(strip.window()).filter(|_| strip.window().is_visible()) {
                overlay::show(hwnd, false);
            }
            return None;
        };
        strip.global::<App>().set_bar_slid(slid as f32 / strip.window().scale_factor());
        if !strip.window().is_visible() {
            strip.window().set_position(slint::PhysicalPosition::new(home.left, home.top));
            let _ = strip.show();
        }
        if let Some(hwnd) = overlay::handle(strip.window()) {
            let back = !overlay::shown(hwnd);
            overlay::place(hwnd, home);
            overlay::show(hwnd, true);
            if back {
                overlay::style(hwnd, true, false);
            }
        }
        Some(home)
    }

    /// Finds a place for every widget that is switched on.
    pub(super) fn lay_strip(&self) {
        let Some(strip) = self.strip.get() else { return };
        let (rows, missing) = {
            let s = &mut *self.s.borrow_mut();
            let (bar, scale) = (s.strip.found.bar, strip.window().scale_factor());
            s.strip.scale = scale;
            let on: Vec<_> = bar::ALL.iter().filter(|w| s.data.beta && s.data.widgets.contains(w.0)).collect();
            let sizes: Vec<_> = on.iter().map(|w| (bar::width(w.0, s.strip.batteries, s.data.battery_names), s.data.widgets_at.get(w.0).copied())).collect();
            let spots = bar::lay(&sizes, &self.free(&s.strip.found, scale));
            let known = bar.right > bar.left;
            let missing: Vec<&str> = on.iter().zip(&spots).filter(|(_, x)| known && x.is_none()).map(|(w, _)| w.1).collect();
            if known && (s.strip.missed.is_none() || s.strip.missing != missing) {
                s.strip.missing = missing.clone();
                // Not for what is back in a moment, while an app opens or closes.
                Timer::single_shot(Duration::from_secs(2), || if let Some(n) = nova() { n.tell_missing() });
            }
            s.strip.places = on.iter().zip(&sizes).zip(&spots).filter_map(|((w, (wide, _)), x)| Some((w.0, (*x)?, *wide))).collect();
            (s.strip.places.iter().map(|(id, x, wide)| Capsule { id: (*id).into(), x: *x, wide: *wide, held: false, spot: *x }).collect::<Vec<_>>(), missing.join(", "))
        };
        self.app().set_widget_note(if missing.is_empty() { String::new() } else { format!("Your taskbar has no room right now for: {missing}.") }.into());
        self.tell_desk();
        let app = strip.global::<App>();
        let old = app.get_capsules();
        // Changed in place, so that they glide to where they go, and only a new one fades in.
        let Some(old) = old.as_any().downcast_ref::<VecModel<Capsule>>() else { return app.set_capsules(list(rows)) };
        for i in (0..old.row_count()).rev() {
            if old.row_data(i).is_some_and(|o| rows.iter().all(|r| r.id != o.id)) {
                old.remove(i);
            }
        }
        for (i, row) in rows.into_iter().enumerate() {
            match old.row_data(i) {
                Some(now) if now == row => {}
                Some(now) if now.id == row.id => old.set_row_data(i, row),
                _ => old.insert(i, row),
            }
        }
    }

    /// Says from the notch which widgets were hidden, once for each time. Nothing at the start, or it would say so every day.
    fn tell_missing(&self) {
        let s = &mut *self.s.borrow_mut();
        let known = s.strip.missed.replace(s.strip.missing.clone());
        let gone: Vec<_> = s.strip.missing.iter().copied().filter(|m| known.as_ref().is_some_and(|k| !k.contains(m))).collect();
        if !gone.is_empty() {
            let title = format!("{} {} hidden", gone.join(", "), if gone.len() == 1 { "is" } else { "are" });
            s.notices.push_back((Instant::now(), notices::Notice { app: HIDDEN.into(), title, text: if gone.len() == 1 { "Your taskbar has no room for it right now" } else { "Your taskbar has no room for them right now" }.into(), ..Default::default() }));
        }
    }

    pub(super) fn show_widgets(&self) {
        {
            let s = self.s.borrow();
            self.app().set_widgets(list(bar::ALL.iter().map(|(id, name, detail)| PillSwitch { id: (*id).into(), name: (*name).into(), detail: (*detail).into(), on: s.data.widgets.contains(*id) })));
            self.tell_desk();
        }
        self.lay_strip();
    }

    pub(super) fn switch_widget(&self, id: &str) {
        {
            let data = &mut self.s.borrow_mut().data;
            if !data.widgets.remove(id) {
                data.widgets.insert(id.into());
            }
        }
        self.changed();
        self.show_widgets();
    }

    // ---- Dragging one along the taskbar ----

    pub(super) fn grab_widget(self: &Rc<Self>, id: &str) {
        let Some(strip) = self.strip.get() else { return };
        {
            let s = &mut *self.s.borrow_mut();
            let Some(place) = s.strip.places.iter().find(|p| p.0 == id) else { return };
            s.strip.held = Some((id.into(), overlay::cursor().0 - s.strip.found.bar.left - (place.1 * strip.window().scale_factor()) as i32));
            // From here on the others stay where they are, instead of closing the gap this one leaves.
            for (id, x, _) in &s.strip.places {
                s.data.widgets_at.insert((*id).into(), *x);
            }
        }
        self.open_card("");
        let weak = Rc::downgrade(self);
        self.carrier.start(TimerMode::Repeated, Duration::from_millis(8), move || if let Some(n) = weak.upgrade() { n.carry() });
    }

    fn carry(&self) {
        let Some(strip) = self.strip.get() else { return };
        let (done, id, x, spot, others) = {
            let s = &mut *self.s.borrow_mut();
            let Some((id, grip)) = s.strip.held.clone() else { return self.carrier.stop() };
            let (bar, scale) = (s.strip.found.bar, strip.window().scale_factor());
            let wide = s.strip.places.iter().find(|p| p.0 == id).map_or(0.0, |p| p.2);
            let x = ((overlay::cursor().0 - bar.left - grip) as f32 / scale).min((bar.right - bar.left) as f32 / scale - wide).max(0.0);
            let others: Vec<_> = s.strip.places.iter().filter(|p| p.0 != id).copied().collect();
            let (spot, moved) = bar::land(x, wide, &others.iter().map(|o| (o.1, o.2)).collect::<Vec<_>>(), &self.free(&s.strip.found, scale));
            (!overlay::pressing() || !s.strip.up, id, x, spot, others.iter().map(|o| o.0).zip(moved).collect::<Vec<_>>())
        };
        if done {
            self.carrier.stop();
            {
                let s = &mut *self.s.borrow_mut();
                s.strip.held = None;
                s.data.widgets_at.insert(id, spot);
                s.data.widgets_at.extend(others.into_iter().map(|(id, x)| (id.to_string(), x)));
                s.unsaved = Some(Instant::now());
            }
            return self.lay_strip();
        }
        let rows = strip.global::<App>().get_capsules();
        for (i, old) in rows.iter().enumerate() {
            let new = match others.iter().find(|o| old.id == o.0) {
                Some((_, x)) => Capsule { x: *x, spot: *x, ..old.clone() },
                None => Capsule { x, spot, held: true, ..old.clone() },
            };
            if new != old {
                rows.set_row_data(i, new);
            }
        }
    }

    /// The parts of the taskbar where a widget can be.
    fn free(&self, found: &Found, scale: f32) -> Vec<(f32, f32)> {
        let own = |x: i32| (x - found.bar.left) as f32 / scale;
        bar::gaps(own(found.bar.right), &found.taken.iter().map(|(l, r)| (own(*l), own(*r))).collect::<Vec<_>>())
    }

    // ---- The card above a widget ----

    /// Opens the card of this widget, or closes it if it is already open or there is no such widget.
    pub(super) fn open_card(self: &Rc<Self>, id: &str) {
        let Some(strip) = self.strip.get() else { return };
        let place = { let s = self.s.borrow(); s.strip.places.iter().find(|p| p.0 == id).copied() };
        let close = place.is_none() || strip.global::<App>().get_card() == id;
        if close && self.card().is_none() {
            return;
        }
        if self.card().is_none() {
            let Ok(card) = CardWindow::new() else { return };
            card.window().on_close_requested(|| CloseRequestResponse::KeepWindowShown);
            card.window().on_winit_window_event(|_, event| {
                if matches!(event, WindowEvent::RedrawRequested) && let Some(n) = nova() {
                    n.draw_glass(glass::CARD);
                }
                EventResult::Propagate
            });
            self.fill(card.global(), card.global());
            *self.card.borrow_mut() = Some(Rc::new(card));
            self.apply();
        }
        let Some(card) = self.card() else { return };
        self.card_used.set(close.then(Instant::now));
        strip.global::<App>().set_card(if close { "" } else { id }.into());
        let seen = overlay::handle(card.window()).is_some_and(overlay::shown);
        if close {
            card.set_open(false);
            let before = self.s.borrow_mut().strip.before.take();
            if let Some(before) = before && taskbar::window() == Some(overlay::in_front()) {
                overlay::bring_to_front(before);
            }
            // A closed card keeps what it shows. Drawing in a hidden window can hold everything up for a second.
            Timer::single_shot(Duration::from_millis(150), || if let Some(n) = nova()
                && n.strip.get().is_some_and(|s| s.global::<App>().get_card().is_empty())
                && let Some(hwnd) = n.card().and_then(|c| overlay::handle(c.window())) {
                overlay::show(hwnd, false);
            });
            return;
        }
        // A taskbar that hides itself stays while it is in front, also when the mouse goes up to the card.
        if let Some(bar) = taskbar::window().filter(|_| taskbar::hides()) {
            let front = overlay::in_front();
            if front != bar {
                self.s.borrow_mut().strip.before = Some(front);
                overlay::bring_to_front(bar);
            }
        }
        // From one widget to another, the card fades out there and in here.
        let other = seen && card.global::<App>().get_card() != id;
        if other {
            card.set_open(false);
        }
        let id = id.to_string();
        Timer::single_shot(Duration::from_millis(if other { 140 } else { 0 }), move || if let Some(n) = nova() { n.show_card(&id) });
    }

    /// Fades the card of this widget in, unless something else was opened by now.
    fn show_card(&self, id: &str) {
        let (Some(strip), Some(card)) = (self.strip.get(), self.card()) else { return };
        let place = { let s = self.s.borrow(); s.strip.places.iter().find(|p| p.0 == id).copied() };
        let Some(place) = place.filter(|_| strip.global::<App>().get_card() == id) else { return };
        card.global::<App>().set_card(id.into());
        self.place_card(place);
        // Windhawk can put its square blur on a new window after it was taken off, so once more before the card is seen and after.
        for after in [30, 200] {
            Timer::single_shot(Duration::from_millis(after), || if let Some(hwnd) = nova().and_then(|n| n.card()).and_then(|c| overlay::handle(c.window())) {
                overlay::clear_effects(hwnd);
            });
        }
        // It has to be drawn once before it can fade.
        Timer::single_shot(Duration::from_millis(30), || if let Some(n) = nova() && let (Some(strip), Some(card)) = (n.strip.get(), n.card()) {
            card.set_open(!strip.global::<App>().get_card().is_empty() && strip.global::<App>().get_card() == card.global::<App>().get_card());
        });
    }

    /// Puts the card above its widget, as tall as what is in it. Also runs while it is open, because that can change.
    fn place_card(&self, (_, x, wide): (&str, f32, f32)) {
        let (Some(strip), Some(card)) = (self.strip.get(), self.card()) else { return };
        let bar = self.s.borrow().strip.found.bar;
        let scale = strip.window().scale_factor();
        let (w, h, gap) = ((321.0 * scale) as i32, ((card.get_need() + 10.0) * scale) as i32, (10.0 * scale) as i32);
        let middle = bar.left + ((x + wide / 2.0) * scale) as i32;
        let left = (middle - w / 2).min(bar.right - w - gap).max(bar.left + gap);
        // A taskbar along the top has its card below it.
        let on_top = self.s.borrow().screens.iter().any(|d| d.area.top == bar.top && d.area.left <= bar.left && bar.left < d.area.right);
        // The gap belongs to the window, so that the card has room to rise through it.
        let top = if on_top { bar.bottom } else { bar.top - h };
        card.set_below(on_top);
        if !card.window().is_visible() {
            card.window().set_position(slint::PhysicalPosition::new(left, top));
            let _ = card.show();
        }
        if let Some(hwnd) = overlay::handle(card.window()) {
            let fresh = !overlay::shown(hwnd) || self.s.borrow().strip.card_cleared != hwnd;
            if fresh {
                self.s.borrow_mut().strip.card_cleared = hwnd;
                overlay::clear_effects(hwnd);
            }
            overlay::place(hwnd, RECT { left, top, right: left + w, bottom: top + h });
            overlay::show(hwnd, true);
            overlay::style(hwnd, false, false);
            if fresh {
                overlay::raise(hwnd);
            }
            self.tend_glass();
        }
    }

    // ---- What they show ----

    pub(super) fn show_drives(&self, drives: &[(String, u64, u64)]) {
        let rows = list(drives.iter().map(|(name, free, all)| Drive {
            name: name.as_str().into(), free: bar::size(*free).into(), detail: format!("{} free of {}", bar::size(*free), bar::size(*all)).into(), part: 1.0 - *free as f32 / *all as f32,
        }));
        self.each(|a| a.set_drives(rows.clone()));
    }

    pub(super) fn show_batteries(&self, found: Vec<Charge>) {
        let (on, off): (Vec<_>, Vec<_>) = found.into_iter().partition(|b| b.here);
        self.s.borrow_mut().strip.batteries = on.len();
        let rows = |found: Vec<Charge>| list(found.into_iter().map(|b| Battery { name: b.name.into(), kind: b.kind.into(), level: b.level as i32, charging: b.charging }));
        let (on, off) = (rows(on), rows(off));
        self.each(|app| {
            app.set_batteries(on.clone());
            app.set_batteries_off(off.clone());
        });
        self.lay_strip();
    }
}

macro_rules! copy {
    ($($set:ident $get:ident,)*) => {
        /// Everything that is the same in every window. What belongs to one window, such as the page it shows, isn't here.
        pub(super) fn copy_app(from: &App<'_>, to: &App<'_>) { $(to.$set(from.$get());)* }
    };
}
copy! {
    set_time get_time, set_small_cover get_small_cover, set_pills get_pills, set_notice_apps get_notice_apps, set_chats get_chats, set_can_next get_can_next, set_can_back get_can_back, set_can_shuffle get_can_shuffle, set_can_repeat get_can_repeat, set_can_seek get_can_seek, set_spotify_ready get_spotify_ready, set_spotify_waiting get_spotify_waiting, set_spotify_hint get_spotify_hint, set_song_spotify get_song_spotify, set_spotify_now get_spotify_now, set_liked get_liked, set_up_next get_up_next, set_speakers get_speakers, set_helpers get_helpers,
    set_notices_blocked get_notices_blocked, set_in_call get_in_call, set_call_ready get_call_ready, set_call_name get_call_name,
    set_call_time get_call_time, set_call_seconds get_call_seconds, set_call_hint get_call_hint, set_call_title get_call_title, set_call_ask get_call_ask, set_call_left get_call_left, set_people get_people, set_muted get_muted, set_deafened get_deafened, set_sharing get_sharing, set_running get_running,
    set_jarvis_open get_jarvis_open, set_jarvis_ready get_jarvis_ready, set_jarvis_installed get_jarvis_installed, set_has_song get_has_song,
    set_song get_song, set_artist get_artist, set_has_cover get_has_cover, set_cover get_cover, set_playing get_playing, set_shuffle get_shuffle,
    set_repeat get_repeat, set_song_part get_song_part, set_song_at get_song_at, set_song_length get_song_length, set_lyrics_found get_lyrics_found,
    set_lyric get_lyric, set_lyric_next get_lyric_next, set_lyric_part get_lyric_part, set_lyric_turn get_lyric_turn, set_rec_sound get_rec_sound,
    set_rec_mic get_rec_mic, set_mic_off get_mic_off, set_mix get_mix, set_levels get_levels, set_cover_one get_cover_one, set_cover_two get_cover_two, set_clock get_clock, set_timer_on get_timer_on,
    set_timer_minutes get_timer_minutes, set_tasks get_tasks, set_next_tasks get_next_tasks, set_seconds get_seconds, set_weekday get_weekday,
    set_month get_month, set_day get_day, set_month_days get_month_days, set_month_start get_month_start, set_week_days get_week_days,
    set_boxes get_boxes, set_board_rows get_board_rows, set_box_kinds get_box_kinds, set_recent_games get_recent_games, set_places get_places,
    set_found_places get_found_places, set_clips get_clips, set_clips_paused get_clips_paused, set_files get_files, set_clip_ready get_clip_ready,
    set_apps get_apps, set_favorites get_favorites, set_apps_loading get_apps_loading, set_loading get_loading, set_gauges get_gauges,
    set_games get_games, set_any_games get_any_games, set_game_filter get_game_filter, set_widgets get_widgets, set_widget_note get_widget_note,
    set_drives get_drives, set_batteries get_batteries, set_batteries_off get_batteries_off, set_timer_left get_timer_left,
    set_timer_part get_timer_part, set_displays get_displays, set_binds get_binds, set_bind_open get_bind_open, set_bind_name get_bind_name,
    set_bind_error get_bind_error, set_bind_note get_bind_note, set_answer_keys get_answer_keys, set_looks get_looks, set_look get_look,
    set_look_parts get_look_parts, set_look_ready get_look_ready, set_look_busy get_look_busy, set_look_changed get_look_changed,
    set_look_note get_look_note, set_version get_version, set_new_version get_new_version, set_notes get_notes, set_update_text get_update_text,
    set_installed_in get_installed_in, set_update_ready get_update_ready, set_file_note get_file_note,
}

#[cfg(test)]
mod tests {
    /// What belongs to one window. Anything new in the shared state has to be put here or in the list above.
    const OWN: &str = "view playing_game near tucked edge_left edge_right corner drop_step drop_over drop_name drop_kinds drop_part pan_on pan_works pan_x pan_y pan_step pan_by pill popped pill_turn notice notice_turn capsules bar_slid card panel welcome rec_step rec_what rec_count rec_time rec_size caller caller_initial music_list reminder reminder_at asked answer searching";

    #[test]
    fn a_window_made_later_gets_everything() {
        let (state, here) = (include_str!("../ui/state.slint"), include_str!("strip.rs"));
        let app = state.split("export global App {").nth(1).unwrap().split("\n}").next().unwrap();
        let listed = here.split("\ncopy! {").nth(1).unwrap().split("\n}").next().unwrap();
        for line in app.lines().map(str::trim).filter(|l| l.starts_with("in property") || l.starts_with("in-out property")) {
            let name = line.split("> ").nth(1).unwrap().split([':', ';']).next().unwrap().replace('-', "_");
            assert!(listed.contains(&format!("set_{name} get_{name},")) != OWN.split(' ').any(|o| o == name), "{name}");
        }
    }
}
