//! The screen recorder as the person sees it: picking, counting down, recording and saving.
use super::*;
use crate::win::{pick::{self, Aim, Kind, Picker}, record::{self, Recorder, Went, What}};
use ::windows::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE};

/// What `rec-step` says in the interface.
pub(super) const IDLE: i32 = 0;
const AIMING: i32 = 1;
const COUNTING: i32 = 2;
const ON: i32 = 3;
const PAUSED: i32 = 4;
const SAVING: i32 = 5;

#[derive(Default)]
pub(super) struct Film {
    picker: Option<Picker>,
    what: Option<What>,
    recorder: Option<Recorder>,
    /// How long it is without what runs now, and since when it runs.
    length: Duration,
    since: Option<Instant>,
    /// The last one, for a click on the notice about it.
    made: Option<PathBuf>,
}

impl Nova {
    pub(super) fn filming(&self) -> i32 {
        self.app().get_rec_step()
    }

    fn film_step(&self, step: i32) {
        self.app().set_rec_step(step);
    }

    /// 0: a part of the screen, 1: a window, 2: a display.
    pub(super) fn aim(&self, kind: i32) {
        if self.filming() != IDLE {
            return;
        }
        if kind == 2 && self.s.borrow().screens.len() < 2 {
            return self.count(pick::display_of(HWND::default()));
        }
        let app = self.app();
        app.set_rec_what(kind);
        app.set_rec_size("".into());
        self.film_step(AIMING);
        self.go("aim");
        let kind = [Kind::Area, Kind::Window, Kind::Display][kind.clamp(0, 2) as usize];
        let picker = Picker::start(kind, |aim| on_ui(move |n| n.aimed(aim)));
        self.s.borrow_mut().film.picker = Some(picker);
    }

    fn aimed(&self, aim: Aim) {
        if self.filming() != AIMING {
            return;
        }
        match aim {
            Aim::Ready => if let Some(hwnd) = overlay::handle(self.notch.window()) { overlay::raise(hwnd) },
            Aim::Size(w, h) => self.app().set_rec_size(format!("{w} × {h}").into()),
            Aim::Cancelled => self.end_film(false),
            Aim::Picked(what) => {
                if let Some(picker) = &self.s.borrow().film.picker {
                    picker.settle();
                }
                self.count(what);
            }
        }
    }

    fn count(&self, what: What) {
        self.s.borrow_mut().film.what = Some(what);
        self.film_step(COUNTING);
        self.app().set_rec_count(3);
        self.go("aim");
        self.filmer.start(TimerMode::Repeated, Duration::from_secs(1), || {
            let Some(n) = nova() else { return };
            let left = n.app().get_rec_count() - 1;
            if left > 0 { n.app().set_rec_count(left) } else { n.film() }
        });
    }

    fn film(&self) {
        self.filmer.stop();
        let (what, sound, mic) = { let s = &mut *self.s.borrow_mut(); (s.film.what.take(), s.data.rec_sound, s.data.rec_mic) };
        let Some(what) = what else { return };
        let folder = record::folder();
        let _ = fs::create_dir_all(&folder);
        let file = folder.join(format!("Recording {}.mp4", Local::now().format("%Y-%m-%d %H.%M.%S")));
        self.hide_from_film(true);
        self.film_step(ON);
        self.app().set_rec_time("0:00".into());
        let recorder = Recorder::start(what, sound, mic, file, |went| on_ui(move |n| n.filmed(went)));
        {
            let film = &mut self.s.borrow_mut().film;
            (film.recorder, film.length, film.since) = (Some(recorder), Duration::ZERO, None);
        }
        self.go("rest");
    }

    /// The notch stays on the screen but not in the picture.
    fn hide_from_film(&self, hide: bool) {
        if let Some(hwnd) = overlay::handle(self.notch.window()) {
            let _ = unsafe { SetWindowDisplayAffinity(hwnd, if hide { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }) };
        }
    }

    fn filmed(&self, went: Went) {
        match went {
            Went::Started(w, h) => {
                self.app().set_rec_size(format!("{w} × {h}").into());
                self.s.borrow_mut().film.since = Some(Instant::now());
            }
            Went::Done(None) => self.film_over(),
            Went::Done(Some(file)) => {
                self.film_over();
                self.keep(std::slice::from_ref(&file));
                self.film_note("Recording saved", "Click to watch it".into(), Some(file));
            }
            Went::Failed(why) => {
                self.film_over();
                self.film_note("The recording stopped", format!("Windows said: {why}"), None);
            }
        }
    }

    fn film_over(&self) {
        {
            let film = &mut self.s.borrow_mut().film;
            (film.recorder, film.picker, film.since) = (None, None, None);
        }
        self.film_step(IDLE);
        self.hide_from_film(false);
    }

    fn film_note(&self, title: &str, text: String, file: Option<PathBuf>) {
        self.show_notice(notices::Notice { app: "Screen recorder".into(), title: title.into(), text, ..Default::default() });
        self.s.borrow_mut().film.made = file;
    }

    /// Plays the recording that the notice on show is about.
    pub(super) fn watch_film(&self, open: bool) -> bool {
        let made = self.s.borrow_mut().film.made.take();
        // Opening a file can let Windows run other messages first, so nothing may still be borrowed.
        made.is_some_and(|file| open && shell::open(&file, ""))
    }

    pub(super) fn film_time(&self) {
        if self.filming() != ON {
            return;
        }
        let length = { let film = &self.s.borrow().film; film.length + film.since.map_or(Duration::ZERO, |s| s.elapsed()) };
        let time = minutes(length);
        if self.app().get_rec_time() != time {
            self.app().set_rec_time(time);
        }
    }

    pub(super) fn pause_film(&self) {
        let pause = self.filming() == ON;
        if !pause && self.filming() != PAUSED {
            return;
        }
        {
            let film = &mut self.s.borrow_mut().film;
            let Some(recorder) = &film.recorder else { return };
            recorder.pause(pause);
            if pause {
                film.length += film.since.take().map_or(Duration::ZERO, |s| s.elapsed());
            } else {
                film.since = Some(Instant::now());
            }
        }
        self.film_step(if pause { PAUSED } else { ON });
    }

    /// Stops what goes on: gives up picking, or ends the recording and saves it or throws it away.
    pub(super) fn end_film(&self, keep: bool) {
        match self.filming() {
            AIMING | COUNTING => {
                self.filmer.stop();
                { let film = &mut self.s.borrow_mut().film; (film.picker, film.what) = (None, None); }
                self.film_step(IDLE);
                if self.app().get_view() == "aim" {
                    self.go("rest");
                }
            }
            ON | PAUSED => {
                let film = &mut self.s.borrow_mut().film;
                film.picker = None;
                if let Some(recorder) = &film.recorder {
                    recorder.end(keep);
                }
                self.film_step(SAVING);
            }
            _ => {}
        }
    }

    pub(super) fn film_key(&self, playing: bool) {
        match self.filming() {
            IDLE if playing => self.count(pick::display_of(overlay::in_front())),
            IDLE if self.app().get_view() == "record" => self.go("rest"),
            IDLE => self.go("record"),
            _ => self.end_film(true),
        }
    }

    pub(super) fn switch_film(&self, which: &str) {
        let (sound, mic) = {
            let s = &mut *self.s.borrow_mut();
            if which == "mic" { s.data.rec_mic = !s.data.rec_mic } else { s.data.rec_sound = !s.data.rec_sound }
            if let Some(recorder) = s.film.recorder.as_ref().filter(|_| which == "mic") {
                recorder.mic(s.data.rec_mic);
            }
            (s.data.rec_sound, s.data.rec_mic)
        };
        self.app().set_rec_sound(sound);
        self.app().set_rec_mic(mic);
        self.changed();
    }

    /// Before this copy ends: a video whose end was never written can't be played.
    pub(super) fn save_film(&self) {
        let recorder = { let film = &mut self.s.borrow_mut().film; film.picker = None; film.recorder.take() };
        if let Some(recorder) = recorder {
            recorder.finish();
        }
    }
}
