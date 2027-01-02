//! Windows notifications on their way through the notch.
use super::*;
use crate::win::notices::{Heard, Notice as Came};

/// One that waited longer than this behind an open page is old news. It is still in Windows' own list.
const STALE: Duration = Duration::from_secs(60);

impl Nova {
    /// Tells Windows' side which notifications are ours to show. None while the notch can't be seen, so Windows shows them.
    pub(super) fn watch_notices(&self) {
        let s = self.s.borrow();
        self.notices.want(if s.data.show && !self.app().get_tucked() { s.data.notices } else { 0 }, &s.data.notice_apps);
    }

    pub(super) fn heard_notice(&self, heard: Heard) {
        match heard {
            Heard::Came(came) => {
                let waiting = &mut self.s.borrow_mut().notices;
                waiting.push_back((Instant::now(), came));
                if waiting.len() > 5 {
                    waiting.pop_front();
                }
            }
            Heard::Blocked(blocked) => {
                self.app().set_notices_blocked(blocked);
                self.tell_desk();
            }
            Heard::Apps(apps) => {
                self.s.borrow_mut().notifiers = apps;
                self.show_notifiers();
            }
        }
    }

    /// The apps to pick from: the ones that are on first, and then by who sent something last.
    fn show_notifiers(&self) {
        let (s, size) = (self.s.borrow(), self.dots(24.0, 24.0));
        let rows = s.notifiers.iter().map(|app| {
            let (has_icon, icon) = sharp(&app.icon, size, false);
            NoticeApp { initial: initial(&app.name), tint: tint(&app.name), id: app.id.as_str().into(), name: app.name.as_str().into(), has_icon, icon, on: s.data.notice_apps.contains(&app.id) }
        });
        self.app().set_notice_apps(list(rows.collect::<Vec<_>>()));
        self.tell_desk();
    }

    pub(super) fn switch_notifier(&self, id: &str) {
        {
            let apps = &mut self.s.borrow_mut().data.notice_apps;
            if !apps.remove(id) {
                apps.insert(id.into());
            }
        }
        self.changed();
        self.watch_notices();
        self.show_notifiers();
    }

    /// Shows the next one that waits. False when there is none.
    pub(super) fn next_notice(&self) -> bool {
        let next = {
            let s = &mut *self.s.borrow_mut();
            std::iter::from_fn(|| s.notices.pop_front()).find(|(at, _)| at.elapsed() < STALE)
        };
        let Some((_, came)) = next else { return false };
        self.show_notice(came);
        true
    }

    pub(super) fn show_notice(&self, came: Came) {
        let app = self.app();
        // The next one takes the place of the last one softly, without the notch closing in between.
        if app.get_view() == "note" {
            app.set_notice_turn(!app.get_notice_turn());
        }
        let (has_icon, icon) = sharp(&came.icon, self.dots(40.0, 40.0), false);
        app.set_notice(Notice { ours: came.app_id.is_empty(), initial: initial(&came.app), tint: tint(&came.app), app: came.app.into(), title: came.title.into(), text: came.text.into(), has_icon, icon });
        self.go("note");
        self.s.borrow_mut().notice = Some((came.id, came.app_id));
    }

    pub(super) fn try_notice(&self) {
        self.show_notice(Came { app: "Nova Desk".into(), title: "Maya".into(), text: "This is what a notification looks like".into(), ..Default::default() });
        self.s.borrow_mut().sample = true;
    }

    /// Takes the one that shows out of Windows' list too, as a click on it there would.
    pub(super) fn end_notice(&self, open: bool) {
        if let Some((id, app)) = self.s.borrow_mut().notice.take().filter(|n| !n.1.is_empty()) {
            self.notices.clear(id);
            if open {
                let _ = self.ask.send(Ask::OpenApp(app));
            }
        }
        self.watch_film(open);
        if open && self.app().get_notice().app == strip::HIDDEN && let Some(n) = nova() {
            n.show_panel("widgets");
        }
        if open || !self.next_notice() {
            self.go("rest");
        }
    }
}
