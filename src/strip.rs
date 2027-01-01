//! The widgets on the taskbar. They are drawn in a window of their own that lies over the taskbar, and every click
//! that isn't on a widget goes through to what is underneath.
use super::*;
use crate::{bar, win::{battery::Battery as Charge, overlay::Fullscreen, taskbar::{self, Found, Moves, Seen}}};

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
}

fn inside(area: RECT, (x, y): (i32, i32)) -> bool {
    (area.left..area.right).contains(&x) && (area.top..area.bottom).contains(&y)
}

fn area(window: &slint::Window) -> RECT {
    let (at, size) = (window.position(), window.size());
    RECT { left: at.x, top: at.y, right: at.x + size.width as i32, bottom: at.y + size.height as i32 }
}

impl Nova {
    pub(super) fn strip_apps(&self) -> impl Iterator<Item = App<'_>> {
        self.strip.get().map(|w| w.global()).into_iter().chain(self.card.get().map(|w| w.global()))
    }

    /// Gives a window that was made later everything the others already know.
    fn fill(self: &Rc<Self>, app: App<'_>) {
        let from = self.app();
        app.set_has_song(from.get_has_song());
        app.set_song(from.get_song());
        app.set_artist(from.get_artist());
        app.set_playing(from.get_playing());
        app.set_has_cover(from.get_has_cover());
        app.set_cover(from.get_cover());
        app.set_small_cover(from.get_small_cover());
        app.set_song_part(from.get_song_part());
        if let Some(strip) = self.strip.get() {
            let from = strip.global::<App>();
            app.set_gauges(from.get_gauges());
            app.set_drives(from.get_drives());
            app.set_batteries(from.get_batteries());
            app.set_batteries_off(from.get_batteries_off());
        }
        self.connect(&[app]);
    }

    fn make_strip(self: &Rc<Self>) -> Option<&StripWindow> {
        if self.strip.get().is_none() {
            let strip = StripWindow::new().ok()?;
            strip.window().on_close_requested(|| CloseRequestResponse::KeepWindowShown);
            self.fill(strip.global());
            let _ = self.strip.set(strip);
            self.apply();
            self.show_tasks();
            self.show_timer();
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
        if open && overlay::pressing() && !over && !self.card.get().is_some_and(|c| inside(area(c.window()), mouse)) {
            // The click already put something else in front.
            self.s.borrow_mut().strip.before = None;
            self.open_card("");
        } else if open && let Some(place) = { let s = self.s.borrow(); s.strip.places.iter().find(|p| card == p.0).copied() } {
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
            let own = |x: i32| (x - bar.left) as f32 / scale;
            let taken: Vec<_> = s.strip.found.taken.iter().map(|(l, r)| (own(*l), own(*r))).collect();
            let on: Vec<_> = bar::ALL.iter().filter(|w| s.data.beta && s.data.widgets.contains(w.0)).collect();
            let sizes: Vec<_> = on.iter().map(|w| (bar::width(w.0, s.strip.batteries, s.data.battery_names), s.data.widgets_at.get(w.0).copied())).collect();
            let spots = bar::lay(&sizes, &bar::gaps(own(bar.right), &taken));
            let known = bar.right > bar.left;
            let missing: Vec<&str> = on.iter().zip(&spots).filter(|(_, x)| known && x.is_none()).map(|(w, _)| w.1).collect();
            s.strip.places = on.iter().zip(&sizes).zip(&spots).filter_map(|((w, (wide, _)), x)| Some((w.0, (*x)?, *wide))).collect();
            (s.strip.places.iter().map(|(id, x, wide)| Capsule { id: (*id).into(), x: *x, wide: *wide, held: false }).collect::<Vec<_>>(), missing.join(", "))
        };
        self.desk.global::<App>().set_widget_note(if missing.is_empty() { String::new() } else { format!("Your taskbar has no room right now for: {missing}.") }.into());
        let app = strip.global::<App>();
        let old = app.get_capsules();
        // Changed in place, so that they glide to where they go.
        if old.iter().map(|c| c.id).eq(rows.iter().map(|c| c.id.clone())) {
            for (i, row) in rows.into_iter().enumerate() {
                if old.row_data(i).as_ref() != Some(&row) {
                    old.set_row_data(i, row);
                }
            }
        } else {
            app.set_capsules(list(rows));
        }
    }

    pub(super) fn show_widgets(&self) {
        {
            let s = self.s.borrow();
            self.desk.global::<App>().set_widgets(list(bar::ALL.iter().map(|(id, name, detail)| PillSwitch { id: (*id).into(), name: (*name).into(), detail: (*detail).into(), on: s.data.widgets.contains(*id) })));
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
        let (done, id, x) = {
            let s = &mut *self.s.borrow_mut();
            let Some((id, grip)) = s.strip.held.clone() else { return self.carrier.stop() };
            let (bar, scale) = (s.strip.found.bar, strip.window().scale_factor());
            let wide = s.strip.places.iter().find(|p| p.0 == id).map_or(0.0, |p| p.2);
            let x = ((overlay::cursor().0 - bar.left - grip) as f32 / scale).min((bar.right - bar.left) as f32 / scale - wide).max(0.0);
            (!overlay::pressing() || !s.strip.up, id, x)
        };
        let rows = strip.global::<App>().get_capsules();
        if let Some((i, row)) = rows.iter().enumerate().find(|(_, c)| c.id == id.as_str()) {
            rows.set_row_data(i, Capsule { x, held: !done, ..row });
        }
        if done {
            self.carrier.stop();
            {
                let s = &mut *self.s.borrow_mut();
                s.strip.held = None;
                s.data.widgets_at.insert(id.clone(), x);
            }
            self.lay_strip();
            // Kept where it ended up, which is not under a button it was dropped on.
            let s = &mut *self.s.borrow_mut();
            if let Some(place) = s.strip.places.iter().find(|p| p.0 == id) {
                s.data.widgets_at.insert(id, place.1);
            }
            s.unsaved = Some(Instant::now());
        }
    }

    // ---- The card above a widget ----

    /// Opens the card of this widget, or closes it if it is already open or there is no such widget.
    pub(super) fn open_card(self: &Rc<Self>, id: &str) {
        let Some(strip) = self.strip.get() else { return };
        let place = { let s = self.s.borrow(); s.strip.places.iter().find(|p| p.0 == id).copied() };
        let close = place.is_none() || strip.global::<App>().get_card() == id;
        if close && self.card.get().is_none() {
            return;
        }
        if self.card.get().is_none() {
            let Ok(card) = CardWindow::new() else { return };
            card.window().on_close_requested(|| CloseRequestResponse::KeepWindowShown);
            self.fill(card.global());
            let _ = self.card.set(card);
            self.apply();
            self.show_tasks();
            self.show_timer();
        }
        let Some(card) = self.card.get() else { return };
        strip.global::<App>().set_card(if close { "" } else { id }.into());
        // A closed card keeps what it shows. Drawing in a hidden window can hold everything up for a second.
        if let (false, Some(place)) = (close, place) {
            card.global::<App>().set_card(id.into());
            self.place_card(place);
            // A taskbar that hides itself stays while it is in front, also when the mouse goes up to the card.
            if let Some(bar) = taskbar::window().filter(|_| taskbar::hides()) {
                let front = overlay::in_front();
                if front != bar {
                    self.s.borrow_mut().strip.before = Some(front);
                    overlay::bring_to_front(bar);
                }
            }
        } else {
            if let Some(hwnd) = overlay::handle(card.window()) {
                overlay::show(hwnd, false);
            }
            let before = self.s.borrow_mut().strip.before.take();
            if let Some(before) = before && taskbar::window() == Some(overlay::in_front()) {
                overlay::bring_to_front(before);
            }
        }
    }

    /// Puts the card above its widget, as tall as what is in it. Also runs while it is open, because that can change.
    fn place_card(&self, (_, x, wide): (&str, f32, f32)) {
        let (Some(strip), Some(card)) = (self.strip.get(), self.card.get()) else { return };
        let bar = self.s.borrow().strip.found.bar;
        let scale = strip.window().scale_factor();
        let (w, h, gap) = ((321.0 * scale) as i32, (card.get_need() * scale) as i32, (10.0 * scale) as i32);
        let middle = bar.left + ((x + wide / 2.0) * scale) as i32;
        let left = (middle - w / 2).min(bar.right - w - gap).max(bar.left + gap);
        // A taskbar along the top has its card below it.
        let on_top = self.s.borrow().screens.iter().any(|d| d.area.top == bar.top && d.area.left <= bar.left && bar.left < d.area.right);
        let top = if on_top { bar.bottom + gap } else { bar.top - gap - h };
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
        }
    }

    // ---- What they show ----

    pub(super) fn show_drives(&self, drives: &[(String, u64, u64)]) {
        let rows = list(drives.iter().map(|(name, free, all)| Drive {
            name: name.as_str().into(), free: bar::size(*free).into(), detail: format!("{} free of {}", bar::size(*free), bar::size(*all)).into(), part: 1.0 - *free as f32 / *all as f32,
        }));
        self.strip_apps().for_each(|a| a.set_drives(rows.clone()));
    }

    pub(super) fn show_batteries(&self, found: Vec<Charge>) {
        let (on, off): (Vec<_>, Vec<_>) = found.into_iter().partition(|b| b.here);
        self.s.borrow_mut().strip.batteries = on.len();
        let rows = |found: Vec<Charge>| list(found.into_iter().map(|b| Battery { name: b.name.into(), kind: b.kind.into(), level: b.level as i32, charging: b.charging }));
        let (on, off) = (rows(on), rows(off));
        for app in self.strip_apps() {
            app.set_batteries(on.clone());
            app.set_batteries_off(off.clone());
        }
        self.lay_strip();
    }
}
