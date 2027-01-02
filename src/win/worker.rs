//! One background thread for everything that could be slow. It only reads what the open page shows.
use super::{Pixels, audio, battery::{self, Battery}, desktop, media::{Order, Player, Song}, shell::{self, Found}, system::{self, Card, Load}};
use crate::{chats::{CHATS, HELPERS}, gauge, recent, steam::{self, Installed}};
use std::{collections::{HashMap, HashSet, VecDeque}, path::PathBuf, sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel}, time::{Duration, Instant}};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};

pub enum Ask {
    Page(String),
    Music(Order),
    Volume(String, f32),
    FindApp(String),
    OpenApp(String),
    /// Looks which chat apps this PC has.
    Chats,
    /// The programs that are open, to pick one to share.
    Running,
    /// The pinned apps, whenever they change.
    Pinned(Vec<String>),
    /// A game, by Steam's number for it.
    Play(i32),
    /// Whether to follow the song while its page is closed, for the lyrics.
    Follow(bool),
    /// Mutes the microphone for every app, or unmutes it.
    Mic,
    FileIcon(PathBuf),
    /// The widgets on the taskbar that can be seen, by id. None while it is hidden or covered.
    Widgets(Vec<String>),
    /// The boxes on the home page. They are only read for while that page is open.
    Board(Vec<String>),
}

pub enum News {
    /// Whether it is open, and whether it is installed.
    Jarvis(bool, bool),
    Song(Option<Song>),
    Cover(Option<Pixels>),
    /// Whether the microphone is muted.
    Mic(bool),
    Mix(Vec<(String, f32, Option<Pixels>)>),
    /// How loud each of those is right now, from 0 to 1.
    Levels(Vec<f32>),
    Apps(Vec<Found>),
    Pinned(Vec<Found>),
    Running(Vec<Found>),
    /// The chat apps that are here. Their word goes where the id would.
    Chats(Vec<Found>),
    /// Name, detail and the readings so far for each box on the PC page.
    Load(Vec<Gauge>),
    /// The same for the widgets on the taskbar, which read less often.
    Small(Vec<Gauge>),
    Drives(Vec<(String, u64, u64)>),
    Batteries(Vec<Battery>),
    Games(Vec<(Installed, Option<Pixels>)>),
    FileIcon(PathBuf, Option<Pixels>),
}

#[derive(Clone, Default)]
pub struct Gauge {
    pub id: &'static str,
    pub title: &'static str,
    pub detail: String,
    pub values: VecDeque<f32>,
}

pub fn start(tell: impl Fn(News) + Copy + Send + 'static) -> Sender<Ask> {
    let (send, asks) = channel();
    std::thread::spawn(move || {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        Worker { tell, player: None, apps: None, pinned: Vec::new(), heard: HashSet::new(), meters: Vec::new(), levels: Vec::new(), mixed_at: None, icons: HashMap::new(), games: Vec::new(), covers: HashMap::new(), load: None, gauges: Vec::new(), follow: false, playing: false, widgets: Vec::new(), board: Vec::new(), home: false, games_at: None, small: Vec::new(), small_at: None, slow_at: None, slow_for: Vec::new() }.run(asks);
    });
    send
}

/// Puts the newest reading at the end of each graph.
fn add(gauges: &mut Vec<Gauge>, now: Vec<(&'static str, &'static str, String, f32)>) {
    gauges.resize_with(now.len(), Gauge::default);
    for (gauge, (id, title, detail, value)) in gauges.iter_mut().zip(now) {
        (gauge.id, gauge.title, gauge.detail) = (id, title, detail);
        gauge.values.push_back(value);
        if gauge.values.len() > gauge::KEEP {
            gauge.values.pop_front();
        }
    }
}

struct Worker<T> {
    tell: T,
    player: Option<Player>,
    apps: Option<(Instant, Vec<Found>)>,
    pinned: Vec<String>,
    /// Apps already in the mixer, so none disappears while the page is open.
    heard: HashSet<String>,
    /// What listens to each row of the mixer, what it said last, and when the rows were read.
    meters: Vec<Vec<windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation>>,
    levels: Vec<f32>,
    mixed_at: Option<Instant>,
    icons: HashMap<PathBuf, Option<Pixels>>,
    games: Vec<Installed>,
    covers: HashMap<PathBuf, Option<Pixels>>,
    /// Only held while the PC page is open.
    load: Option<(Load, Option<Card>)>,
    gauges: Vec<Gauge>,
    follow: bool,
    playing: bool,
    widgets: Vec<String>,
    board: Vec<String>,
    home: bool,
    games_at: Option<Instant>,
    small: Vec<Gauge>,
    /// When the widgets were last read, and the ones that hardly change.
    small_at: Option<Instant>,
    slow_at: Option<Instant>,
    slow_for: Vec<String>,
}

impl<T: Fn(News) + Copy + Send + 'static> Worker<T> {
    fn run(mut self, asks: Receiver<Ask>) {
        let mut page = String::new();
        let (mut jarvis, mut looked) = (None, None::<Instant>);
        self.find_games();
        loop {
            if looked.is_none_or(|l| l.elapsed() > Duration::from_secs(2)) {
                looked = Some(Instant::now());
                let now = desktop::jarvis_running();
                if jarvis != Some(now) {
                    jarvis = Some(now);
                    (self.tell)(News::Jarvis(now, now || desktop::jarvis_installed()));
                }
            }
            let live = matches!(page.as_str(), "home" | "music" | "vol" | "pc");
            let music = self.follow || self.pinned_here("music");
            let pause = match page.as_str() { "vol" => 40, "pc" => 500, _ if live || (music && self.playing) => 1000, _ if self.shown().is_empty() => 3000, _ => 2000 };
            self.tend_widgets();
            match asks.recv_timeout(Duration::from_millis(pause)) {
                Ok(ask) => self.answer(ask, &mut page),
                Err(RecvTimeoutError::Timeout) => {
                    if page == "vol" {
                        self.read_levels();
                        if self.mixed_at.is_some_and(|m| m.elapsed() < Duration::from_secs(1)) {
                            continue;
                        }
                    }
                    if live {
                        self.refresh(&page);
                    }
                    if music && page != "music" && page != "home" {
                        self.refresh("music");
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn answer(&mut self, ask: Ask, page: &mut String) {
        match ask {
            Ask::Page(new) => {
                self.home = new == "home";
                if new == "pc" {
                    self.gauges.clear();
                    self.ready_load(true);
                } else if !self.dials() {
                    self.load = None;
                } else if self.home {
                    self.ready_load(true);
                    self.small_at = None;
                }
                self.ready_slow();
                // On the home page a game played just now should come first, but it isn't worth reading every time.
                if new == "steam" || (self.home && self.pinned_here("games") && self.games_at.is_none_or(|g| g.elapsed() > Duration::from_secs(300))) {
                    self.find_games();
                }
                self.heard.clear();
                self.refresh(&new);
                if new == "apps" || new == "home" {
                    self.show_pinned();
                    self.find_apps("");
                }
                *page = new;
            }
            Ask::Music(order) => {
                if let Some(player) = &self.player {
                    let _ = player.order(order);
                }
                std::thread::sleep(Duration::from_millis(120));
                self.refresh("music");
            }
            Ask::Volume(name, value) => {
                let _ = audio::set(&name, value);
            }
            Ask::FindApp(typed) => self.find_apps(&typed),
            Ask::OpenApp(id) => {
                shell::open_app(&id);
            }
            Ask::Chats => self.find_chats(),
            Ask::Running => (self.tell)(News::Running(shell::running())),
            Ask::Pinned(ids) => {
                self.pinned = ids;
                if page == "apps" || page == "home" {
                    self.show_pinned();
                }
            }
            Ask::Play(id) => {
                shell::open(format!("steam://rungameid/{id}"), "");
            }
            Ask::Mic => {
                let _ = audio::mute_mic();
                self.refresh("quick");
            }
            Ask::Follow(on) => {
                self.follow = on;
                if on {
                    self.refresh("music");
                }
            }
            Ask::Widgets(now) => {
                let new = now.iter().any(|w| !self.widgets.contains(w));
                self.widgets = now;
                if self.dials() {
                    self.ready_load(self.pinned_here("gpu"));
                } else if page != "pc" {
                    self.load = None;
                }
                if new {
                    self.small_at = None;
                    self.ready_slow();
                    if self.pinned_here("music") {
                        self.refresh("music");
                    }
                }
            }
            Ask::Board(now) => {
                self.board = now;
                if self.home {
                    if self.dials() {
                        self.ready_load(self.pinned_here("gpu"));
                    }
                    self.ready_slow();
                    self.refresh("home");
                }
            }
            Ask::FileIcon(path) => {
                let icon = shell::file_icon(&path);
                (self.tell)(News::FileIcon(path, icon));
            }
        }
    }

    fn pinned_here(&self, widget: &str) -> bool {
        // One box on the home page shows all the dials.
        let all = matches!(widget, "cpu" | "ram" | "gpu") && self.home && self.board.iter().any(|b| b == "pc");
        all || self.shown().iter().any(|w| *w == widget)
    }

    /// Everything that can be seen now, on the taskbar and on the home page.
    fn shown(&self) -> Vec<&String> {
        self.widgets.iter().chain(self.board.iter().filter(|_| self.home)).collect()
    }

    /// Reads what hardly changes as soon as something new needs it. A taskbar that hides itself, or the home page,
    /// brings the same ones back every time, and they don't change that fast.
    fn ready_slow(&mut self) {
        if self.shown().iter().any(|w| !self.slow_for.contains(w)) {
            self.slow_at = None;
        }
    }

    fn dials(&self) -> bool {
        ["cpu", "ram", "gpu"].iter().any(|w| self.pinned_here(w))
    }

    /// Use is measured between two looks, so the first one is taken here.
    fn ready_load(&mut self, card: bool) {
        if self.load.is_none() {
            let mut load = Load::default();
            load.processor();
            self.load = Some((load, None));
            std::thread::sleep(Duration::from_millis(120));
        }
        if let Some((_, found)) = self.load.as_mut().filter(|l| card && l.1.is_none()) {
            *found = Card::find();
        }
    }

    fn read_load(&mut self) -> Vec<(&'static str, &'static str, String, f32)> {
        let Some((load, card)) = &mut self.load else { return Vec::new() };
        let (used, detail) = system::memory();
        let mut now = vec![("cpu", "Processor", load.name.clone(), load.processor() as f32), ("ram", "Memory", detail, used as f32)];
        if let Some(card) = card {
            let (busy, filled, detail) = card.read();
            now.extend([("gpu", "Graphics card", card.name.clone(), busy), ("vram", "Video memory", detail, filled)]);
        }
        now
    }

    /// Reads what the widgets on the taskbar show: the dials every two seconds, and the rest every minute.
    fn tend_widgets(&mut self) {
        let due = |last: Option<Instant>, ms| last.is_none_or(|l| l.elapsed() > Duration::from_millis(ms));
        if self.dials() && due(self.small_at, 1900) {
            self.small_at = Some(Instant::now());
            let now = self.read_load();
            add(&mut self.small, now);
            (self.tell)(News::Small(self.small.clone()));
        }
        if !self.shown().is_empty() && due(self.slow_at, 60_000) {
            (self.slow_at, self.slow_for) = (Some(Instant::now()), self.shown().into_iter().cloned().collect());
            (self.tell)(News::Drives(system::drives()));
            if self.pinned_here("battery") {
                // Devices can take a while to answer.
                let tell = self.tell;
                std::thread::spawn(move || tell(News::Batteries(battery::list())));
            }
        }
    }

    fn refresh(&mut self, page: &str) {
        match page {
            "music" | "home" => {
                if self.player.is_none() {
                    self.player = Player::new().ok();
                }
                self.playing = false;
                match self.player.as_mut().and_then(|p| p.now().ok()) {
                    Some((song, art)) if !song.title.is_empty() => {
                        self.playing = song.playing;
                        (self.tell)(News::Song(Some(song)));
                        if let Some(art) = art {
                            (self.tell)(News::Cover(art));
                        }
                    }
                    _ => (self.tell)(News::Song(None)),
                }
                if page == "home" && self.pinned_here("quick") {
                    self.refresh("quick");
                }
            }
            "quick" => (self.tell)(News::Mic(audio::mic_muted().unwrap_or(false))),
            "vol" => {
                let mut all = audio::list().unwrap_or_default();
                // Helpers in the background open sound streams they never use. Only apps that are open or heard count.
                let open = if self.heard.is_empty() { shell::with_windows() } else { HashSet::new() };
                all.retain(|c| c.active || self.heard.contains(&c.name) || c.path.as_ref().is_some_and(|p| open.contains(p)));
                all.truncate(7);
                self.mixed_at = Some(Instant::now());
                self.levels.resize(all.len(), 0.0);
                self.meters = all.iter_mut().map(|c| std::mem::take(&mut c.meters)).collect();
                self.heard.extend(all.iter().map(|c| c.name.clone()));
                let rows = all.into_iter().map(|c| {
                    let icon = c.path.and_then(|p| self.icons.entry(p).or_insert_with_key(|p| shell::file_icon(p)).clone());
                    (c.name, c.volume, icon)
                }).collect();
                (self.tell)(News::Mix(rows));
            }
            "pc" => {
                let now = self.read_load();
                add(&mut self.gauges, now);
                (self.tell)(News::Load(self.gauges.clone()));
            }
            _ => {}
        }
    }

    /// Rises at once and falls slowly, like the meters people know. Speech peaks low, so the root makes it show.
    fn read_levels(&mut self) {
        let now: Vec<f32> = self.meters.iter().zip(&self.levels).map(|(m, was)| {
            let new = audio::level(m).sqrt().max(was * 0.85);
            if new < 0.02 { 0.0 } else { new }
        }).collect();
        if now != self.levels {
            self.levels = now;
            (self.tell)(News::Levels(self.levels.clone()));
        }
    }

    /// Everything that can be opened. New apps get installed now and then, so it is read again after ten minutes.
    fn read_apps(&mut self) {
        if self.apps.as_ref().is_none_or(|(when, _)| when.elapsed() > Duration::from_secs(600)) {
            // The old list is better than none when Windows can't give a new one.
            if let Ok(apps) = shell::apps() {
                self.apps = Some((Instant::now(), apps));
            }
        }
    }

    /// The apps with these ids, in the same order and with their icons.
    fn with_icons(&mut self, ids: &[String]) -> Vec<Found> {
        let Some((_, apps)) = &mut self.apps else { return Vec::new() };
        ids.iter().filter_map(|id| {
            let app = apps.iter_mut().find(|a| a.id == *id)?;
            app.icon = app.icon.take().or_else(|| shell::app_icon(id));
            Some(app.clone())
        }).collect()
    }

    /// The latest apps, or the ones that match what was typed.
    fn find_apps(&mut self, typed: &str) {
        self.read_apps();
        let Some((_, apps)) = &self.apps else { return (self.tell)(News::Apps(Vec::new())) };
        let mut hits = if typed.trim().is_empty() {
            recent::latest(apps.iter().map(|a| a.id.as_str()), &shell::opened())
        } else {
            shell::search(apps, typed).iter().map(|a| a.id.clone()).collect()
        };
        hits.truncate(6);
        let found = self.with_icons(&hits);
        (self.tell)(News::Apps(found));
    }

    fn find_chats(&mut self) {
        self.read_apps();
        let Some((_, apps)) = &self.apps else { return };
        let ids: Vec<(&str, String)> = CHATS.iter().chain(&HELPERS).filter_map(|(word, _)| Some((*word, apps.iter().filter(|a| a.id.to_lowercase().contains(word)).min_by_key(|a| a.id.len())?.id.clone()))).collect();
        let found = ids.into_iter().filter_map(|(word, id)| Some(Found { id: word.into(), ..self.with_icons(&[id]).pop()? })).collect();
        (self.tell)(News::Chats(found));
    }

    fn show_pinned(&mut self) {
        self.read_apps();
        let ids = self.pinned.clone();
        let found = self.with_icons(&ids);
        (self.tell)(News::Pinned(found));
    }

    fn find_games(&mut self) {
        self.games_at = Some(Instant::now());
        self.games = desktop::steam().map(|s| steam::games(&s)).unwrap_or_default();
        // The covers in view first, and then the ones that need scrolling to.
        for shown in [3, self.games.len()] {
            let new: Vec<_> = self.games.iter().take(shown).filter_map(|g| g.cover.clone()).filter(|c| !self.covers.contains_key(c)).collect();
            if shown > 3 && new.is_empty() {
                break;
            }
            for cover in new {
                let picture = std::fs::read(&cover).ok().and_then(|bytes| shell::picture(&bytes, 128));
                self.covers.insert(cover, picture);
            }
            let list = self.games.iter().map(|g| (g.clone(), g.cover.as_ref().and_then(|c| self.covers.get(c).cloned().flatten()))).collect();
            (self.tell)(News::Games(list));
            if self.games.len() <= 3 {
                break;
            }
        }
    }
}
