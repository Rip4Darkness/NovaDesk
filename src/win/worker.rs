//! One background thread for everything that could be slow. It only reads what the open page shows.
use super::{Pixels, audio, desktop, media::{Order, Player, Song}, shell::{self, Found}, system::{self, Load}};
use crate::steam::{self, Installed};
use std::{collections::VecDeque, path::PathBuf, sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel}, time::{Duration, Instant}};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};

pub enum Ask {
    Page(String),
    Music(Order),
    Volume(String, f32),
    FindApp(String),
    OpenApp(usize),
    Play(usize),
    FileIcon(PathBuf),
}

pub enum News {
    Jarvis(bool),
    Song(Option<Song>),
    Cover(Option<Pixels>),
    Mix(Vec<(String, f32)>),
    Apps(Vec<Found>),
    Load { cpu: Vec<f32>, memory: Vec<f32>, detail: String },
    Games(Vec<(Installed, Option<Pixels>)>),
    FileIcon(PathBuf, Option<Pixels>),
}

pub fn start(tell: impl Fn(News) + Send + 'static) -> Sender<Ask> {
    let (send, asks) = channel();
    std::thread::spawn(move || {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        Worker { tell, player: None, apps: None, shown: Vec::new(), games: Vec::new(), load: Load::default(), cpu: VecDeque::new(), memory: VecDeque::new() }.run(asks);
    });
    send
}

struct Worker<T> {
    tell: T,
    player: Option<Player>,
    apps: Option<(Instant, Vec<Found>)>,
    shown: Vec<String>,
    games: Vec<Installed>,
    load: Load,
    cpu: VecDeque<f32>,
    memory: VecDeque<f32>,
}

impl<T: Fn(News)> Worker<T> {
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
                    (self.tell)(News::Jarvis(now));
                }
            }
            let live = matches!(page.as_str(), "music" | "vol" | "pc");
            match asks.recv_timeout(Duration::from_secs(if live { 1 } else { 3 })) {
                Ok(ask) => self.answer(ask, &mut page),
                Err(RecvTimeoutError::Timeout) if live => self.refresh(&page),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn answer(&mut self, ask: Ask, page: &mut String) {
        match ask {
            Ask::Page(new) => {
                if new == "pc" {
                    self.cpu.clear();
                    self.memory.clear();
                    self.load.processor();
                    std::thread::sleep(Duration::from_millis(120));
                }
                if new == "steam" {
                    self.find_games();
                }
                if new == "apps" {
                    self.find_apps("");
                }
                self.refresh(&new);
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
            Ask::OpenApp(i) => {
                if let Some(id) = self.shown.get(i) {
                    shell::open_app(id);
                }
            }
            Ask::Play(i) => {
                if let Some(game) = self.games.get(i) {
                    shell::open(format!("steam://rungameid/{}", game.id), "");
                }
            }
            Ask::FileIcon(path) => {
                let icon = shell::file_icon(&path);
                (self.tell)(News::FileIcon(path, icon));
            }
        }
    }

    fn refresh(&mut self, page: &str) {
        match page {
            "music" => {
                if self.player.is_none() {
                    self.player = Player::new().ok();
                }
                match self.player.as_mut().and_then(|p| p.now().ok()) {
                    Some((song, art)) if !song.title.is_empty() => {
                        (self.tell)(News::Song(Some(song)));
                        if let Some(art) = art {
                            (self.tell)(News::Cover(art));
                        }
                    }
                    _ => (self.tell)(News::Song(None)),
                }
            }
            "vol" => (self.tell)(News::Mix(audio::list().unwrap_or_default())),
            "pc" => {
                let (used, detail) = system::memory();
                for (bars, value) in [(&mut self.cpu, self.load.processor()), (&mut self.memory, used)] {
                    bars.push_back(value as f32);
                    if bars.len() > 20 {
                        bars.pop_front();
                    }
                }
                (self.tell)(News::Load { cpu: self.cpu.iter().copied().collect(), memory: self.memory.iter().copied().collect(), detail });
            }
            _ => {}
        }
    }

    fn find_apps(&mut self, typed: &str) {
        // New apps get installed now and then, so the list is read again after ten minutes.
        if self.apps.as_ref().is_none_or(|(when, _)| when.elapsed() > Duration::from_secs(600)) {
            self.apps = shell::apps().ok().map(|a| (Instant::now(), a));
        }
        let Some((_, apps)) = &mut self.apps else { return (self.tell)(News::Apps(Vec::new())) };
        let hits: Vec<String> = shell::search(apps, typed).iter().take(6).map(|a| a.id.clone()).collect();
        let list = hits.iter().filter_map(|id| {
            let app = apps.iter_mut().find(|a| a.id == *id)?;
            app.icon = app.icon.take().or_else(|| shell::app_icon(id));
            Some(app.clone())
        }).collect();
        self.shown = hits;
        (self.tell)(News::Apps(list));
    }

    fn find_games(&mut self) {
        let mut found = desktop::steam().map(|s| steam::games(&s)).unwrap_or_default();
        found.truncate(3);
        let with_covers = found.iter().map(|g| (g.clone(), g.cover.as_ref().and_then(|c| shell::picture(&std::fs::read(c).ok()?, 128)))).collect();
        self.games = found;
        (self.tell)(News::Games(with_covers));
    }
}
