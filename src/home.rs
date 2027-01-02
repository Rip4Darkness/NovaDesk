//! The home page and the clock page: their boxes, the date, and the time in other places.
use super::*;
use crate::{board::{self, Spot}, zones::{self, Zone}};
use chrono::Datelike;

impl Nova {
    /// Shows the boxes where they are in the settings.
    pub(super) fn show_board(&self) {
        let (board, carried) = { let s = self.s.borrow(); (s.data.board.clone(), s.carried.clone()) };
        // While one is dragged, `from` stays where it was picked up.
        self.draw_board(&board, carried.as_deref());
        let _ = self.ask.send(Ask::Board(board.iter().map(|b| b.id.clone()).collect()));
        self.app().set_box_kinds(list(board::ALL.iter().map(|k| PillSwitch { id: k.id.into(), name: k.name.into(), detail: k.detail.into(), on: board.iter().any(|b| b.id == k.id) })));
        self.tell_desk();
    }

    fn draw_board(&self, board: &[Spot], from: Option<&[Spot]>) {
        let rows: Vec<BoardBox> = board.iter().map(|b| {
            let start = from.and_then(|f| f.iter().find(|f| f.id == b.id)).unwrap_or(b);
            let name = board::ALL.iter().find(|k| k.id == b.id).map_or("", |k| k.name);
            BoardBox { id: b.id.as_str().into(), name: name.into(), x: b.x, y: b.y, w: b.w, h: b.h, from_x: start.x, from_y: start.y }
        }).collect();
        let desk = self.desk();
        for app in [self.app()].into_iter().chain(desk.as_ref().map(|d| d.global())) {
            app.set_board_rows(board::rows(board));
            let old = app.get_boxes();
            // Changed in place, so that they glide to where they go and the one being dragged keeps the mouse.
            if old.iter().map(|b| b.id).eq(rows.iter().map(|b| b.id.clone())) {
                for (i, row) in rows.iter().enumerate() {
                    if old.row_data(i).as_ref() != Some(row) {
                        old.set_row_data(i, row.clone());
                    }
                }
            } else {
                app.set_boxes(list(rows.clone()));
            }
        }
    }

    /// Lays the home page out again around the box that is being moved or resized, always starting from how it was.
    pub(super) fn carry_box(&self, id: &str, lay: impl Fn(&[Spot]) -> Vec<Spot>, moving: bool) {
        let Some(from) = self.s.borrow().carried.clone() else { return };
        let board = lay(&from);
        // Only the box under the mouse stays where it was. The others go to their new places at once.
        let held: Vec<Spot> = from.into_iter().filter(|b| moving && b.id == id).collect();
        self.draw_board(&board, Some(&held));
        self.s.borrow_mut().data.board = board;
    }

    /// The home page's clock and date.
    pub(super) fn show_clock(&self) {
        let (app, now) = (self.app(), Local::now());
        let seconds = now.num_seconds_from_midnight() as f32;
        if app.get_seconds() == seconds {
            return;
        }
        app.set_seconds(seconds);
        let day: SharedString = now.format("%-d").to_string().into();
        if app.get_day() == day && app.get_week_days().row_count() > 0 {
            return;
        }
        app.set_weekday(now.format("%A").to_string().into());
        app.set_month(now.format("%B").to_string().into());
        app.set_day(day);
        let starts = desktop::week_starts();
        let names = ["S", "M", "T", "W", "T", "F", "S"];
        app.set_week_days(list((0..7).map(|i| names[(starts + i) % 7].into())));
        let first = now.date_naive().with_day(1).unwrap_or_default();
        app.set_month_start(((first.weekday().num_days_from_sunday() as usize + 7 - starts) % 7) as i32);
        app.set_month_days(first.num_days_in_month() as i32);
    }

    // ---- Other places ----

    fn place(name: &str, zone: &str, country: Option<&str>) -> Option<City> {
        let shown = zones::show(zone, Local::now())?;
        let detail = country.map_or(shown.detail, Into::into);
        Some(City { name: name.into(), detail: detail.into(), time: shown.time.into(), seconds: shown.seconds, day: shown.day, zone: zone.into() })
    }

    pub(super) fn show_places(&self) {
        let rows: Vec<City> = self.s.borrow().data.zones.iter().filter_map(|z| Self::place(&z.name, &z.zone, None)).collect();
        self.app().set_places(list(rows));
    }

    pub(super) fn find_places(&self, typed: &str) {
        self.app().set_found_places(list(zones::search(typed).into_iter().take(20).filter_map(|(name, country, zone)| Self::place(&name, &zone, Some(&country)))));
    }

    pub(super) fn add_place(&self, i: i32) {
        let Some(row) = self.app().get_found_places().row_data(i as usize) else { return };
        {
            let zones = &mut self.s.borrow_mut().data.zones;
            zones.push(Zone { name: row.name.into(), zone: row.zone.into() });
            *zones = zones::tidy(std::mem::take(zones));
        }
        self.changed();
        self.show_places();
    }
}
