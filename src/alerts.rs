//! Windows notifications on their way through the notch.
use super::*;
use crate::{chats::{ANY, CHATS, HELPERS}, discord::Message, win::notices::{Heard, Notice as Came}};

/// One that waited longer than this behind an open page is old news. It is still in Windows' own list.
const STALE: Duration = Duration::from_secs(60);

impl Nova {
    /// Tells Windows' side which notifications are ours to show. None while the notch can't be seen, so Windows shows them.
    pub(super) fn watch_notices(&self) {
        let s = self.s.borrow();
        let seen = s.data.show && !self.app().get_tucked();
        let (mut which, mut apps) = (if seen { s.data.notices } else { 0 }, s.data.notice_apps.clone());
        // Messages that come from Discord itself would be there twice, so Windows' pop-ups of it are taken too.
        let mut more: Vec<String> = s.data.chats.iter().map(|word| format!("{ANY}{word}")).collect();
        if s.chats {
            more.extend(["Discord", "DiscordPTB", "DiscordCanary"].map(|n| format!("com.squirrel.{n}.{n}")));
        }
        if seen && !more.is_empty() {
            if which == 0 {
                apps.clear();
            }
            which = if which == 1 { 1 } else { 2 };
            apps.extend(more);
        }
        self.notices.want(which, &apps);
    }

    pub(super) fn heard_notice(&self, heard: Heard) {
        match heard {
            Heard::Came(came) if self.s.borrow().chats && came.app_id.to_lowercase().contains("discord") => {
                // Most are the same message that Discord sends itself, a moment sooner or later. The rest are about calls and friends.
                Timer::single_shot(Duration::from_millis(900), move || if let Some(n) = nova() {
                    let twin = n.s.borrow().chatted.is_some_and(|at| at.elapsed() < Duration::from_secs(3));
                    if twin { n.s.borrow_mut().twins.push(came.id) } else { n.queue_notice(came) }
                });
            }
            Heard::Came(came) => self.queue_notice(came),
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

    fn queue_notice(&self, came: Came) {
        let waiting = &mut self.s.borrow_mut().notices;
        waiting.push_back((Instant::now(), came));
        if waiting.len() > 5 {
            waiting.pop_front();
        }
    }

    /// A message from Discord, with the picture of who sent it.
    pub(super) fn heard_message(&self, message: Message, face: Option<Pixels>) {
        {
            let s = &mut *self.s.borrow_mut();
            s.chatted = Some(Instant::now());
            if !s.chats || !s.data.show {
                return;
            }
        }
        if !self.app().get_tucked() {
            self.queue_notice(Came { app: "Discord".into(), title: message.title, text: message.text, icon: face, chat: message.channel, ..Default::default() });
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

    /// The chat apps to switch on, each with its own icon if this PC has it.
    pub(super) fn show_chats(&self, found: &[Found]) {
        let (s, size) = (self.s.borrow(), self.dots(34.0, 34.0));
        let rows = |apps: &[(&str, &str)]| list(apps.iter().map(|(word, name)| {
            let here = found.iter().find(|f| f.id == *word);
            let (has_icon, icon) = here.map_or_else(Default::default, |f| sharp(&f.icon, size, false));
            ChatApp { id: (*word).into(), name: (*name).into(), initial: initial(name), tint: tint(name), here: here.is_some(), has_icon, icon, on: s.data.chats.contains(*word) }
        }).collect::<Vec<_>>());
        let (chats, helpers) = (rows(&CHATS), rows(&HELPERS));
        self.each(|a| {
            a.set_chats(chats.clone());
            a.set_helpers(helpers.clone());
        });
    }

    pub(super) fn switch_chat(&self, word: &str) {
        let on = {
            let chats = &mut self.s.borrow_mut().data.chats;
            if !chats.remove(word) { chats.insert(word.into()) } else { false }
        };
        for rows in [self.app().get_chats(), self.app().get_helpers()] {
            for (i, row) in rows.iter().enumerate().filter(|(_, r)| r.id == word) {
                rows.set_row_data(i, ChatApp { on, ..row });
            }
        }
        self.changed();
        self.watch_notices();
    }

    /// Opens the question in the person's own app or browser, filled in and not sent. That needs no key and costs nothing.
    pub(super) fn ask_helper(&self, which: i32, text: &str) {
        let Some(text) = Some(text.trim()).filter(|t| !t.is_empty()).and_then(|t| windows::Foundation::Uri::EscapeComponent(&t.into()).ok()) else { return };
        let app = which == 1 && self.app().get_helpers().iter().any(|h| h.id == "claude" && h.here);
        if !(app && shell::open(format!("claude://claude.ai/new?q={text}"), "")) {
            shell::open(format!("https://{}{text}", if which == 1 { "claude.ai/new?q=" } else { "chatgpt.com/?q=" }), "");
        }
        self.go("rest");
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
        // A person's picture fills the circle, and the app's icon goes in its corner. Discord's has its own mark there.
        let person = came.face.is_some() || !came.chat.is_empty();
        let (has_icon, icon) = if came.face.is_some() { sharp(&came.face, self.dots(56.0, 56.0), true) } else { sharp(&came.icon, self.dots(if person { 56.0 } else { 48.0 }, if person { 56.0 } else { 48.0 }), person) };
        let (has_mark, mark) = if came.face.is_some() { sharp(&came.icon, self.dots(22.0, 22.0), false) } else { Default::default() };
        app.set_notice(Notice { chat: person, has_mark, mark, ours: came.app_id.is_empty() && came.chat.is_empty(), initial: initial(if came.chat.is_empty() { &came.app } else { &came.title }), tint: tint(if came.chat.is_empty() { &came.app } else { &came.title }), app: came.app.into(), title: came.title.into(), text: came.text.into(), has_icon, icon });
        self.go("note");
        let s = &mut *self.s.borrow_mut();
        s.notice = Some((came.id, came.app_id));
        s.chat = came.chat;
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
        let (chat, twins) = { let s = &mut *self.s.borrow_mut(); if s.chat.is_empty() { Default::default() } else { (std::mem::take(&mut s.chat), std::mem::take(&mut s.twins)) } };
        twins.into_iter().for_each(|id| self.notices.clear(id));
        if open && !chat.is_empty() {
            self.discord.ask(discord::Ask::Chat(chat));
            shell::show_discord();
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
