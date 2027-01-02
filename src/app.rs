//! Joins the interface to Windows: what opens, when it closes, and what each button does.
#[path = "strip.rs"]
mod strip;
use strip::copy_app;
#[path = "home.rs"]
mod home;
#[path = "alerts.rs"]
mod alerts;
#[path = "glass.rs"]
mod glass;
#[path = "film.rs"]
mod film;
use crate::{convert, discord::{Call, Going, SHOWN, State as Link}, gauge, shrink, pills::{self, Seen}, spot, tones,
    focus::Focus,
    lyrics::{self, Line},
    steam::Installed,
    keys, looks::{self, Job, LOOKS, Now, PIECES}, settings::{self, Data, THEMES},
    tasks::{self, Item},
    update::{self, Update},
    win::{Pixels, activity::{Activity, Want}, desktop, devices::{self, Devices}, discord::{self, Discord}, convert::convert as transform, keys::{self as listener, Heard, Keys, Wanted}, looks as windhawk, media::{self, Order, Song}, notices::{self, Notices}, overlay, screens::{self, Screen}, shell::{self, Found}, sounds::{self, Sounds}, spotify, system, taskbar, worker::{self, Ask, News}},
    *,
};
use chrono::{Local, TimeDelta, Timelike};
use slint::{
    CloseRequestResponse, Color, ComponentHandle, Image, Model, ModelRc, SharedString, Timer, TimerMode, VecModel,
    winit_030::{EventResult, WinitWindowAccessor, winit::{event::{ElementState, MouseButton, WindowEvent}, platform::windows::{CornerPreference, WindowAttributesExtWindows}}},
};
use std::{cell::{Cell, OnceCell, RefCell}, collections::{HashMap, VecDeque}, fs, path::{Path, PathBuf}, rc::Rc, sync::mpsc::Sender, time::{Duration, Instant}};
use windows::Win32::{Foundation::{HWND, RECT}, System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize}};

/// The size of the see-through window the notch moves around in.
const ROOM: (f32, f32) = (1040.0, 620.0);
/// How wide the open notch is at 100%, and the space an island keeps around itself.
const OPEN: f32 = 638.0;
const GAP: f32 = 12.0;
/// How far below the notch's edge still counts as being on it.
const EDGE: f32 = 6.0;
/// Where the see-through themes begin in the list: Liquid Glass and Partial Glass.
const GLASS: i32 = 8;

struct Nova {
    notch: NotchWindow,
    /// The app window, and the size it was last closed at. Only there while it is open, because every window holds on to
    /// graphics memory, also when it is hidden.
    desk: RefCell<Option<Rc<DeskWindow>>>,
    desk_size: Cell<Option<slint::PhysicalSize>>,
    /// The widgets on the taskbar, made when they are first needed.
    strip: OnceCell<StripWindow>,
    /// The card above them. It goes again when it hasn't been open for a while.
    card: RefCell<Option<Rc<CardWindow>>>,
    card_used: Cell<Option<Instant>>,
    /// Since when nothing but the small notch is there or memory was last given back, and how often it was given back since.
    calm: Cell<(Instant, u32)>,
    carrier: Timer,
    _tray: Tray,
    ask: Sender<Ask>,
    keys: Option<Keys>,
    sounds: Sounds,
    discord: Discord,
    activity: Activity,
    spotify: Sender<spotify::Ask>,
    /// The song Spotify was last asked about, and its address there.
    looked: RefCell<String>,
    track: RefCell<String>,
    notices: Notices,
    devices: Devices,
    mover: Timer,
    panner: Timer,
    /// Moves the lyrics along. It only runs while they can be seen.
    singer: Timer,
    /// Counts down to a recording.
    filmer: Timer,
    glass: RefCell<glass::Glass>,
    s: RefCell<State>,
}

struct State {
    data: Data,
    screens: Vec<Screen>,
    size: [i32; 4],
    tasks: Vec<Item>,
    /// What was copied, and when.
    clips: VecDeque<(String, Instant)>,
    clips_paused: bool,
    /// Copied from the Clipboard page just now. The list stays as it is, so it doesn't move under the mouse.
    copied: Option<String>,
    games: Vec<(Installed, Option<Pixels>)>,
    files: Vec<(PathBuf, Option<Pixels>)>,
    focus: Focus,
    /// The person is in Nova Desk: its window is in front, or the mouse is on the open notch.
    inside: bool,
    /// Something is open that Escape closes, and a mouse button was down at the last look.
    escapes: bool,
    down: bool,
    /// The mouse was on the notch, or something happened in it.
    touched: Instant,
    /// When the mouse arrived on the notch, if hovering opens it.
    rested: Option<Instant>,
    typing: bool,
    before_typing: HWND,
    front: HWND,
    /// The notch window whose effects were already cleared. Hiding and showing the notch can make a new one.
    cleared: HWND,
    /// Whether the app window has the glass theme's blur, and which window that was.
    glass: (bool, HWND),
    reminding: Option<usize>,
    /// The banner on show is only a preview from the Alerts panel.
    sample: bool,
    recording: Option<Recording>,
    taken: Vec<usize>,
    /// Counts the lists of shortcuts sent to Windows, so a late answer to an old one is ignored.
    round: u32,
    update: Option<Update>,
    busy: bool,
    last_tick: Instant,
    last_wall: std::time::SystemTime,
    last_slow: Instant,
    unsaved: Option<Instant>,
    /// The Discord call, and since when.
    call: Option<(Call, Instant)>,
    call_kept: Instant,
    /// Pictures of people in calls by their id, large and small, and the name of each picture.
    faces: HashMap<String, (String, Image, Image)>,
    pill_ends: Option<Instant>,
    /// Files held over the notch, and the ones that were let go there.
    hovering: Vec<PathBuf>,
    dropped: Vec<PathBuf>,
    /// Set while the notch is being dragged or is still gliding into place.
    drag: Option<Drag>,
    pan: Option<Pan>,
    /// What is playing and when that was read.
    song: Option<(Song, Instant)>,
    /// The song the words below belong to.
    words_for: (String, String),
    words: Vec<Line>,
    look: Look,
    strip: strip::Strip,
    /// The home page as it was when a box was picked up, until it is let go.
    carried: Option<Vec<crate::board::Spot>>,
    /// Notifications that wait for the notch, the one that shows, and the apps that send them.
    notices: VecDeque<(Instant, notices::Notice)>,
    notice: Option<(u32, String)>,
    notifiers: Vec<Found>,
    /// Messages come from Discord itself, when the last one did, and the conversation of the one that shows.
    chats: bool,
    chatted: Option<Instant>,
    chat: String,
    /// The same messages in Windows' own list, which go from there with the next one that is closed.
    twins: Vec<u32>,
    film: film::Film,
    /// Devices that wait for the pop-up before them, and the number of the one on show.
    arrived: VecDeque<pills::Device>,
    arrival: u32,
}

/// The Windows look panel: what Windhawk has now, and what the person picked but hasn't applied.
#[derive(Default)]
struct Look {
    now: Vec<Now>,
    /// None: the person's own settings.
    found: Option<usize>,
    pick: Option<usize>,
    on: [bool; PIECES.len()],
    /// Which parts are on in the person's own settings.
    own: [bool; PIECES.len()],
}

/// Scrolling with the middle mouse button, for as long as it is held, or until the next click if it was only clicked.
struct Pan {
    /// In the settings window, not the notch.
    desk: bool,
    /// Where the button went down, in the screen's pixels.
    from: (i32, i32),
    since: Instant,
    held: bool,
    moved: bool,
}

/// The open notch on its way along the top edge. Lengths are in the interface's own units.
struct Drag {
    held: bool,
    moved: bool,
    /// Where the mouse was, in the screen's pixels, and where the notch's middle was when it was picked up.
    mouse: i32,
    from: f32,
    at: f32,
}

/// The shortcut being changed in the dialog.
struct Recording {
    id: usize,
    pressed: Option<Result<String, &'static str>>,
    /// Set while Windows is being asked whether the new keys are free: what to go back to if not.
    trying: Option<Option<String>>,
}

impl State {
    fn bind(&self, i: usize) -> &str {
        self.data.binds.get(keys::ALL[i].0).map_or(keys::ALL[i].2, |k| k)
    }
}

thread_local!(static NOVA: RefCell<Option<Rc<Nova>>> = const { RefCell::new(None) });

fn nova() -> Option<Rc<Nova>> {
    NOVA.with(|n| n.borrow().clone())
}

thread_local! {
    /// The next window made is the app window.
    static MAKING_DESK: Cell<bool> = const { Cell::new(false) };
}

/// Runs on the interface thread, from any other one.
fn on_ui(act: impl FnOnce(Rc<Nova>) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(n) = nova() {
            act(n);
        }
    });
}

fn list<T: Clone + 'static>(items: impl IntoIterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items.into_iter().collect::<Vec<_>>()))
}

fn picture(pixels: &Option<Pixels>) -> (bool, Image) {
    pixels.as_ref().map_or((false, Image::default()), |p| (true, Image::from_rgba8_premultiplied(p.clone())))
}

/// A picture at just the size it is drawn at, in the screen's pixels. The graphics card skips most of a picture that is
/// more than twice too large, which gives icons jagged edges. `fill`: it covers the box instead of fitting inside it.
fn sharp(pixels: &Option<Pixels>, (w, h): (f32, f32), fill: bool) -> (bool, Image) {
    let small = pixels.as_ref().and_then(|p| {
        let (x, y) = (w / p.width() as f32, h / p.height() as f32);
        shrink::shrink(p, if fill { x.max(y) } else { x.min(y) })
    });
    picture(if small.is_some() { &small } else { pixels })
}

fn readings(gauges: Vec<worker::Gauge>) -> ModelRc<Reading> {
    list(gauges.into_iter().map(|g| {
        let (line, area) = gauge::graph(&Vec::from(g.values.clone()));
        Reading { id: g.id.into(), title: g.title.into(), detail: g.detail.into(), value: g.values.back().map_or(0, |v| v.round() as i32), line: line.into(), area: area.into() }
    }))
}

/// The same name always gets the same colour.
fn tint(name: &str) -> Color {
    const TINTS: [u32; 6] = [0xff5b8def, 0xffe08a4f, 0xff58b57a, 0xffb18de6, 0xffe0727f, 0xff4bb3c4];
    Color::from_argb_encoded(TINTS[name.bytes().map(usize::from).sum::<usize>() % TINTS.len()])
}

/// False for what comes and goes by itself.
fn is_page(view: &str) -> bool {
    !matches!(view, "rest" | "ring" | "note" | "due" | "drop" | "aim")
}

fn initial(name: &str) -> SharedString {
    // Not the star or bracket that a name may start with.
    name.chars().find(|c| c.is_alphanumeric()).or(name.chars().next()).map(|c| c.to_uppercase().to_string()).unwrap_or_default().into()
}

fn minutes(d: Duration) -> SharedString {
    let s = d.as_secs();
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }.into()
}

/// Since when the call is going, kept through a restart and through losing Discord for a moment.
fn call_file() -> PathBuf {
    settings::folder().join("call.json")
}

/// Since when the call is going, also writing down that it still is.
fn keep_call(id: &str, began: Option<Instant>) -> Instant {
    let (now, file) = (Local::now().timestamp(), call_file());
    let going = match began {
        Some(b) => Going { id: id.into(), began: now - b.elapsed().as_secs() as i64, seen: now },
        None => settings::load::<Going>(&file).again(id, now),
    };
    let _ = settings::save(&file, &going);
    began.or_else(|| Instant::now().checked_sub(Duration::from_secs((now - going.began) as u64))).unwrap_or_else(Instant::now)
}

fn settings_file() -> PathBuf {
    settings::folder().join("settings.json")
}
fn tasks_file() -> PathBuf {
    settings::folder().join("tasks.json")
}
fn files_file() -> PathBuf {
    settings::folder().join("files.json")
}

fn alone() -> bool {
    system::only_one(|| on_ui(|n| n.open_desk()), || { let _ = slint::quit_event_loop(); })
}

/// What was open before a restart, so that it comes back the same.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    /// The settings window's panel, position, size and whether it was maximised.
    desk: Option<(String, [i32; 4], bool)>,
    /// The notch's open page.
    page: Option<String>,
}

impl Place {
    fn to_words(&self) -> String {
        let desk = self.desk.as_ref().map(|(panel, [x, y, w, h], big)| format!("{panel},{x},{y},{w},{h},{}", *big as i32)).unwrap_or_default();
        format!("{desk}/{}", self.page.as_deref().unwrap_or_default())
    }
    pub fn from_words(words: &str) -> Place {
        let (desk, page) = words.split_once('/').unwrap_or_default();
        let parts: Vec<&str> = desk.split(',').collect();
        let spot: Vec<i32> = parts.iter().skip(1).filter_map(|p| p.parse().ok()).collect();
        Place {
            desk: <[i32; 5]>::try_from(spot).ok().map(|[x, y, w, h, big]| (parts[0].into(), [x, y, w, h], big == 1)),
            page: Some(page).filter(|p| !p.is_empty()).map(Into::into),
        }
    }
}

/// `back`: this copy takes over from a running one, and opens what was open there.
pub fn run(quiet: bool, back: Option<Place>) -> Result<(), slint::PlatformError> {
    if back.is_none() && !alone() {
        return Ok(());
    }
    let data = settings::load::<Data>(&settings_file()).tidy();
    let mut tasks: Vec<Item> = settings::load(&tasks_file());
    let files: Vec<PathBuf> = settings::load(&files_file());
    let focus = Focus::new(data.focus);
    tasks.retain(|t| !t.done);
    let first = !data.welcomed;
    // The app window gets Windows' own rounded corners. The others must be bare ones from the start.
    slint::BackendSelector::new().with_winit_window_attributes_hook(|a| {
        if !MAKING_DESK.get() { a.with_resizable(false).with_skip_taskbar(true).with_undecorated_shadow(false) } else { a.with_corner_preference(CornerPreference::Round) }
    }).select()?;
    overlay::bare_from_the_start();
    let notch = NotchWindow::new()?;
    fonts::add();
    let _ = notch.window().scale_factor();
    let tray = Tray::new()?;
    tray.set_size(desktop::tray_size());
    let now = Instant::now();
    let n = Rc::new(Nova {
        notch,
        desk: RefCell::default(),
        desk_size: Cell::default(),
        strip: OnceCell::new(),
        card: RefCell::default(),
        card_used: Cell::default(),
        calm: Cell::new((now, 0)),
        carrier: Timer::default(),
        _tray: tray,
        ask: worker::start(|news| on_ui(|n| n.hear(news))),
        keys: Some(Keys::listen(|heard| on_ui(|n| n.pressed(heard)))),
        sounds: Sounds::listen(|seen| on_ui(|n| n.saw(seen))),
        notices: Notices::listen(|heard| on_ui(|n| n.heard_notice(heard))),
        devices: Devices::listen(|heard| on_ui(|n| match heard {
            devices::Heard::Device(device) => n.saw(Seen::Device(device)),
            devices::Heard::Batteries(found) => if n.strip.get().is_some() { n.show_batteries(found) },
        })),
        activity: Activity::start(),
        discord: Discord::listen(|news| on_ui(|n| n.heard_discord(news))),
        spotify: spotify::listen(|news| on_ui(|n| n.heard_spotify(news))),
        looked: Default::default(),
        track: Default::default(),
        singer: Timer::default(),
        filmer: Timer::default(),
        mover: Timer::default(),
        panner: Timer::default(),
        glass: Default::default(),
        s: RefCell::new(State {
            data, screens: Vec::new(), size: screens::size(), tasks, clips: VecDeque::new(), clips_paused: false, copied: None, games: Vec::new(), files: files.into_iter().map(|f| (f, None)).collect(), focus,
            inside: false, escapes: false, down: false, touched: now, rested: None, typing: false, before_typing: HWND::default(), front: HWND::default(), cleared: HWND::default(), glass: (false, HWND::default()),
            reminding: None, sample: false, recording: None, taken: Vec::new(), round: 0, update: None, busy: false,
            last_tick: now, last_wall: std::time::SystemTime::now(), last_slow: now - Duration::from_secs(60), unsaved: None, call: None, call_kept: now, faces: HashMap::new(), pill_ends: None, hovering: Vec::new(), dropped: Vec::new(), drag: None, pan: None, song: None, words_for: Default::default(), words: Vec::new(), look: Look::default(), strip: Default::default(), carried: None, notices: VecDeque::new(), notice: None, notifiers: Vec::new(), chats: false, chatted: None, chat: String::new(), twins: Vec::new(), film: Default::default(), arrived: VecDeque::new(), arrival: 0,
        }),
    });
    NOVA.with(|slot| *slot.borrow_mut() = Some(n.clone()));
    n.connect(&n.app());
    n.connect_windows();
    // Before the notch is first shown, so that it never appears somewhere else for a moment.
    n.find_screens(true);
    n.apply();
    n.show_tasks();
    n.show_clips();
    n.show_files();
    n.show_timer();
    if back.is_none() {
        n.set_keys();
    }
    let app = n.app();
    app.set_version(VERSION.into());
    app.set_notes(plain(NOTES).into());
    app.set_update_text("Nova Desk is up to date".into());
    app.set_installed_in(std::env::current_exe().ok().and_then(|e| Some(e.parent()?.display().to_string())).unwrap_or_default().into());
    n.heard_discord(discord::News::State(Link::Closed));
    app.set_apps_loading(true);
    app.set_welcome(first);
    n._tray.show()?;
    if first || !quiet {
        n.open_desk();
    }
    if let Some(place) = back {
        n.take_over(place);
    }
    let (pinned, files) = { let s = n.s.borrow(); (s.data.pinned.clone(), s.files.iter().map(|f| f.0.clone()).collect::<Vec<_>>()) };
    let _ = n.ask.send(Ask::Pinned(pinned));
    let _ = n.ask.send(Ask::Follow(n.s.borrow().data.lyrics));
    for file in files {
        let _ = n.ask.send(Ask::FileIcon(file));
    }
    update::clean_up();
    n.check_updates(true);

    let timer = Rc::new(Timer::default());
    let again = Rc::downgrade(&timer);
    timer.start(TimerMode::Repeated, Duration::from_millis(50), move || {
        let (Some(n), Some(timer)) = (nova(), again.upgrade()) else { return };
        // Quick only while the mouse is near the notch, so it costs next to nothing the rest of the time.
        timer.set_interval(Duration::from_millis(if n.tick() { 30 } else { 120 }));
    });
    slint::run_event_loop_until_quit()?;
    n.save_film();
    n.save_now();
    NOVA.with(|slot| slot.borrow_mut().take());
    Ok(())
}

impl Nova {
    /// Does this in every window there is now. The notch's comes first and always has everything, so that a window made
    /// later can copy it.
    fn each(&self, act: impl Fn(App<'_>)) {
        act(self.app());
        if let Some(desk) = self.desk() { act(desk.global()); }
        self.each_strip(act);
    }
    /// Shows the app window what changed in the notch's copy.
    fn tell_desk(&self) {
        if let Some(desk) = self.desk() { copy_app(&self.app(), &desk.global()); }
    }
    fn desk(&self) -> Option<Rc<DeskWindow>> {
        self.desk.borrow().clone()
    }
    fn card(&self) -> Option<Rc<CardWindow>> {
        self.card.borrow().clone()
    }
    fn app(&self) -> App<'_> {
        self.notch.global()
    }

    // ---- Settings ----

    /// While a game runs, the game is what belongs on the Discord profile.
    fn show_activity(&self, playing: bool) {
        let on = { let s = self.s.borrow(); s.data.discord && s.data.activity };
        self.activity.want(if !on { Want::Off } else if playing { Want::Hidden } else { Want::Shown });
    }

    /// Puts the saved settings into both windows and into Windows itself.
    fn apply(&self) {
        let data = self.s.borrow().data.clone();
        self.discord.ask(discord::Ask::Messages(data.messages));
        self.discord.ask(discord::Ask::On(data.discord));
        self.show_activity(self.app().get_playing_game());
        let (desk, card) = (self.desk(), self.card());
        for set in [self.notch.global::<Settings>()].into_iter().chain(desk.as_ref().map(|w| w.global())).chain(self.strip.get().map(|w| w.global())).chain(card.as_ref().map(|w| w.global())) {
            set.set_show(data.show);
            set.set_games(data.games);
            set.set_hover(data.hover);
            set.set_shape(data.shape);
            set.set_stay(data.stay);
            set.set_note_stay(data.note_stay);
            set.set_small(data.small);
            set.set_big(data.big);
            set.set_calls(data.calls);
            set.set_notices(data.notices);
            set.set_reminders(data.reminders);
            set.set_boot(data.boot);
            set.set_tray(data.tray);
            set.set_sounds(data.sounds);
            set.set_beta(data.beta);
            set.set_jarvis(data.jarvis);
            set.set_discord(data.discord);
            set.set_messages(data.messages);
            set.set_activity(data.activity);
            set.set_steam(data.steam);
            set.set_spot_a(data.spots.first().map(Into::into).unwrap_or_default());
            set.set_spot_b(data.spots.get(1).map(Into::into).unwrap_or_default());
            set.set_helper(data.helper);
            set.set_lyrics(data.lyrics);
            set.set_widgets_locked(data.widgets_locked);
            set.set_battery_names(data.battery_names);
        }
        for theme in [self.notch.global::<Theme>()].into_iter().chain(desk.as_ref().map(|w| w.global())).chain(self.strip.get().map(|w| w.global())).chain(card.as_ref().map(|w| w.global())) {
            theme.invoke_pick(data.theme);
        }
        if data.show {
            let _ = self.notch.show();
        } else {
            let _ = self.notch.hide();
        }
        self.find_screens(true);
        self.show_binds();
        self.show_pills();
        self.watch_notices();
        self.show_widgets();
        self.show_board();
        self.app().set_rec_sound(data.rec_sound);
        self.app().set_rec_mic(data.rec_mic);
    }

    // ---- Small pop-ups ----

    /// Fills the list of them, and has Windows report only the ones that are on.
    fn show_pills(&self) {
        let s = self.s.borrow();
        let on = |id: &str| s.data.show && !s.data.pills_off.contains(id);
        if let Some(keys) = &self.keys {
            keys.watch(on("caps") || on("num"), on("power"));
        }
        self.sounds.set(sounds::Want { speakers: on("volume") || on("sound"), mic: on("mic"), headphones: on("device") });
        self.devices.set(on("device"));
        // Charging means nothing on a PC without a battery.
        let listed = pills::ALL.iter().filter(|p| p.0 != "power" || listener::battery().is_some());
        self.app().set_pills(list(listed.map(|(id, name, detail)| PillSwitch { id: (*id).into(), name: (*name).into(), detail: (*detail).into(), on: !s.data.pills_off.contains(*id) })));
        self.tell_desk();
    }

    fn saw(&self, seen: Seen) {
        if let Seen::Device(device) = &seen {
            let app = self.app();
            let showing = app.get_popped() && app.get_pill().id == "device";
            let s = &mut *self.s.borrow_mut();
            // More about one that waits, or about the one that showed a moment ago.
            if let Some(one) = s.arrived.iter_mut().find(|d| d.turn != 0 && d.turn == device.turn) {
                *one = device.clone();
                return;
            }
            if device.turn != 0 && device.turn == s.arrival && !showing {
                return;
            }
            // What is known of the same device from before is out of date.
            s.arrived.retain(|d| d.name != device.name);
            if showing && app.get_pill().name != device.name.as_str() && (device.turn == 0 || device.turn != s.arrival) {
                s.arrived.push_back(device.clone());
                s.arrived.truncate(4);
                // The one on show makes way a little sooner.
                s.pill_ends = s.pill_ends.map(|end| end.min(Instant::now() + Duration::from_millis(1200)));
                return;
            }
            s.arrival = device.turn;
        }
        let wanted = { let s = self.s.borrow(); s.data.show && !s.data.pills_off.contains(seen.id()) };
        if wanted && self.app().get_view() == "rest" {
            self.show_pill(&seen);
        }
    }

    fn show_pill(&self, seen: &Seen) {
        // A name takes longer to read than a switch.
        self.pop(seen.id(), seen.words(), match seen { Seen::Device(_) => 3500, Seen::Power(..) => 2500, _ => 1500 });
        if let Seen::Device(device) = seen {
            let pill = self.app().get_pill();
            self.app().set_pill(Pill { kind: device.kind.into(), ..pill });
        }
    }

    fn pop(&self, id: &str, words: pills::Words, stay: u64) {
        // Never in place of the button that stops a recording.
        if self.filming() != film::IDLE {
            return;
        }
        // A different one comes in softly, the same one only changes its state.
        if self.app().get_popped() && self.app().get_pill().id != id {
            self.app().set_pill_turn(!self.app().get_pill_turn());
        }
        self.app().set_popped(true);
        self.app().set_pill(Pill { id: id.into(), name: words.name.into(), state: words.state.into(), on: words.on, part: words.part, kind: "".into() });
        self.s.borrow_mut().pill_ends = Some(Instant::now() + Duration::from_millis(stay));
    }

    fn end_pill(&self) {
        if self.s.borrow_mut().pill_ends.take().is_some() {
            // What it says stays, because it is still seen while it fades.
            self.app().set_popped(false);
            let next = self.s.borrow_mut().arrived.pop_front();
            if let Some(next) = next {
                // After the last one is out of sight.
                Timer::single_shot(Duration::from_millis(250), move || if let Some(n) = nova() { n.saw(Seen::Device(next)) });
            }
        }
    }

    /// The app window is the only place settings are changed, so it is the one that is read.
    fn settings_changed(&self) {
        let early;
        {
            let desk = self.desk();
            let set = desk.as_ref().map_or_else(|| self.notch.global::<Settings>(), |d| d.global());
            let s = &mut *self.s.borrow_mut();
            let (boot, beta) = (s.data.boot, s.data.beta);
            s.data = Data {
                show: set.get_show(), games: set.get_games(), hover: set.get_hover(), shape: set.get_shape(), stay: set.get_stay(), note_stay: set.get_note_stay(), small: set.get_small(), big: set.get_big(),
                calls: set.get_calls(), notices: set.get_notices(), notice_apps: s.data.notice_apps.clone(), reminders: set.get_reminders(), boot: set.get_boot(), tray: set.get_tray(),
                sounds: set.get_sounds(), beta: set.get_beta(), jarvis: set.get_jarvis(), discord: set.get_discord(), messages: set.get_messages(), activity: set.get_activity(), chats: s.data.chats.clone(), steam: set.get_steam(),
                spots: [set.get_spot_a(), set.get_spot_b()].iter().filter(|s| !s.is_empty()).map(Into::into).collect(), helper: set.get_helper(),
                spot: s.data.spot, display: s.screens.get(set.get_display() as usize).map_or_else(|| s.data.display.clone(), |d| d.id.clone()),
                welcomed: !desk.as_ref().map_or_else(|| self.app(), |d| d.global()).get_welcome(),
                theme: s.data.theme, focus: s.data.focus, lyrics: s.data.lyrics, rec_sound: s.data.rec_sound, rec_mic: s.data.rec_mic, pinned: s.data.pinned.clone(), game_filter: s.data.game_filter, games_hidden: s.data.games_hidden.clone(), binds: s.data.binds.clone(), binds_off: s.data.binds_off.clone(), pills_off: s.data.pills_off.clone(),
                widgets: s.data.widgets.clone(), widgets_at: s.data.widgets_at.clone(), widgets_locked: set.get_widgets_locked(), battery_names: set.get_battery_names(),
                board: s.data.board.clone(), zones: s.data.zones.clone(),
            }.tidy();
            early = s.data.beta && !beta;
            if boot != s.data.boot {
                desktop::start_with_windows(s.data.boot);
            }
            s.unsaved = Some(Instant::now());
            self.app().set_welcome(!s.data.welcomed);
        }
        self.apply();
        if early {
            self.check_updates(true);
        }
        let app = self.app();
        let (view, set) = (app.get_view(), self.notch.global::<Settings>());
        if (view == "discord" && !set.get_discord()) || (view == "steam" && !set.get_steam()) {
            self.go("home");
        }
    }

    fn save_now(&self) {
        let s = &mut *self.s.borrow_mut();
        if s.unsaved.take().is_some() {
            let _ = settings::save(&settings_file(), &s.data);
            let _ = settings::save(&tasks_file(), &s.tasks);
            let _ = settings::save(&files_file(), &s.files.iter().map(|f| &f.0).collect::<Vec<_>>());
        }
    }

    fn changed(&self) {
        self.s.borrow_mut().unsaved = Some(Instant::now());
    }

    // ---- The notch ----

    fn go(&self, page: &str) {
        let app = self.app();
        {
            let s = &mut *self.s.borrow_mut();
            s.touched = Instant::now();
            s.sample = false;
        }
        self.end_pill();
        let was = app.get_view();
        if was != page {
            app.set_view(page.into());
            app.set_music_list("".into());
        }
        if matches!(page, "home" | "clock") {
            self.show_clock();
            self.show_places();
        }
        if matches!(page, "clip" | "home") {
            self.show_clips();
        }
        if page == "rest" {
            self.stop_typing(true);
        }
        let _ = self.ask.send(Ask::Page(page.into()));
        // The icons of the apps with a spot, once they can be seen.
        if page != "rest" && app.get_helpers().row_count() == 0 {
            let _ = self.ask.send(Ask::Chats);
        }
        self.tend_glass();
        if was != page && (was == "ring" || page == "ring") {
            self.set_keys();
        }
    }

    /// Opens on the call while there is one.
    fn open(&self) {
        self.open_page(if self.app().get_in_call() { "discord" } else { "home" });
    }

    /// Opens this page, unless it is gone by now.
    fn open_page(&self, page: &str) {
        let set = self.notch.global::<Settings>();
        let gone = page == "jarvis" || (page == "discord" && !set.get_discord()) || (page == "steam" && !set.get_steam());
        self.go(if gone { "home" } else { page });
    }

    /// The card goes after a while without being opened. Once only the small notch has been there for a moment, Windows gets
    /// back everything that was only needed for what was open.
    fn free_memory(&self, now: Instant, calm: bool) {
        if self.card_used.get().is_some_and(|t| now.duration_since(t) > Duration::from_secs(20)) {
            self.card_used.set(None);
            self.card.borrow_mut().take();
            self.calm.set((now, 0));
        }
        let calm = calm && self.filming() == 0 && (self.card().is_none() || self.card_used.get().is_some());
        let (since, times) = self.calm.get();
        // Work in the background brings some of it back, so again after half a minute, and then less and less often.
        let wait = if times == 0 { 6 } else { 15 << times.min(6) };
        if !calm {
            self.calm.set((now, 0));
        } else if now.duration_since(since) > Duration::from_secs(wait) {
            self.calm.set((now, times + 1));
            system::give_back();
        }
    }

    /// Runs many times a second. True while the mouse is near the notch.
    fn tick(self: &Rc<Self>) -> bool {
        let app = self.app();
        let now = Instant::now();
        let (typing, stay, note_stay, games, woke, slow) = {
            let s = &mut *self.s.borrow_mut();
            // The PC slept if the wall clock moved on much further than this timer did.
            let wall = std::time::SystemTime::now();
            let gap = wall.duration_since(s.last_wall).unwrap_or_default();
            (s.last_tick, s.last_wall) = (now, wall);
            let slow = now.duration_since(s.last_slow) > Duration::from_secs(2);
            if slow {
                s.last_slow = now;
            }
            (s.typing, s.data.stay, s.data.note_stay, s.data.games, gap > Duration::from_secs(10), slow)
        };
        if woke {
            self.set_keys();
        }
        // Games change the resolution as they start, and the notch has to be right at once.
        let size = screens::size();
        let resized = std::mem::replace(&mut self.s.borrow_mut().size, size) != size;
        if slow {
            let s = &mut *self.s.borrow_mut();
            if let Some((call, since)) = s.call.as_ref().filter(|_| s.call_kept.elapsed() > Duration::from_secs(60)) {
                keep_call(&call.id, Some(*since));
                s.call_kept = now;
            }
        }
        if woke || slow || resized {
            self.find_screens(woke || resized);
        }

        let desk = self.desk();
        let desk_hwnd = desk.as_ref().and_then(|d| overlay::handle(d.window()));
        if let Some(hwnd) = desk_hwnd {
            let s = &mut *self.s.borrow_mut();
            let glass = s.data.theme >= GLASS;
            overlay::own_buttons(hwnd);
            // Left alone unless it was ours, because other apps restyle windows too.
            if s.glass != (glass, hwnd) && (glass || s.glass.0) {
                overlay::blur(hwnd, glass);
            }
            s.glass = (glass, hwnd);
        }

        let view = app.get_view();
        if slow {
            self.free_memory(now, view == "rest" && desk.is_none());
        }
        let front = overlay::in_front();
        let full = overlay::fullscreen(front);
        let playing = full.playing;
        if app.get_playing_game() != playing {
            app.set_playing_game(playing);
            self.show_activity(playing);
        }
        let tucked = full.covered && !games;
        if app.get_tucked() != tucked {
            app.set_tucked(tucked);
            self.watch_notices();
        }
        let mut near = false;
        if let Some(hwnd) = overlay::handle(self.notch.window()).filter(|_| self.notch.window().is_visible()) {
            let scale = self.notch.window().scale_factor();
            let spot = self.notch.window().position();
            let (x, y) = overlay::cursor();
            let half = self.notch.get_body_width() * scale / 2.0;
            let middle = spot.x as f32 + self.notch.get_body_left() * scale + half;
            let held = { let s = self.s.borrow(); s.drag.as_ref().is_some_and(|d| d.held) || s.pan.as_ref().is_some_and(|p| !p.desk) || (s.carried.is_some() && overlay::pressing()) };
            let bottom = (self.notch.get_body_top() + self.notch.get_body_height()) * scale;
            let (dx, dy) = ((x as f32 - middle).abs(), y as f32 - spot.y as f32);
            // The gap above an island belongs to it, so reaching for the screen edge can't make it flicker.
            let on = held || !playing && !tucked && view != "aim" && dx <= half && (-1.0..=bottom + if app.get_near() { EDGE * scale } else { 0.0 }).contains(&dy);
            near = dx <= half + 300.0 * scale && (-1.0..=bottom + 200.0 * scale).contains(&dy);
            if app.get_near() != on {
                app.set_near(on);
                let s = &mut *self.s.borrow_mut();
                s.rested = (on && s.data.hover).then_some(now);
            }
            // Whoever drags a window along the top edge isn't reaching for the notch, and after letting go has to come back to it.
            if overlay::pressing() {
                self.s.borrow_mut().rested = None;
            }
            // A short wait, so that passing by on the way to something else doesn't open it.
            let rested = self.s.borrow().rested;
            if view == "rest" && rested.is_some_and(|r| now.duration_since(r) > Duration::from_millis(150)) {
                self.s.borrow_mut().rested = None;
                self.open();
            }
            overlay::style(hwnd, !on, typing);
            if std::mem::replace(&mut self.s.borrow_mut().cleared, hwnd) != hwnd {
                overlay::clear_effects(hwnd);
            }
            let moved = self.s.borrow().front != front;
            // A game that starts can put itself in front a moment later, or again with every change of the resolution.
            if (moved || (full.covered && taskbar::in_front_of(front, hwnd))) && !(full.covered && overlay::capturing(front)) {
                overlay::raise(hwnd);
            }
            if moved {
                self.s.borrow_mut().front = front;
                if typing && front != hwnd {
                    self.stop_typing(false);
                }
            }
            if on || typing {
                self.s.borrow_mut().touched = now;
            }
        }
        let open = !matches!(view.as_str(), "rest" | "ring" | "note" | "due" | "aim");
        let inside = (open && app.get_near()) || [desk_hwnd, overlay::handle(self.notch.window())].contains(&Some(front));
        let shown = open && view != "drop";
        // Escape stays with the other apps unless there is something here for it to close.
        let escapes = ((shown || view == "aim") && !playing) || self.strip.get().is_some_and(|w| !w.global::<App>().get_card().is_empty());
        let (changed, pressed) = {
            let (s, down) = (&mut *self.s.borrow_mut(), overlay::pressing());
            let changed = (s.inside, s.escapes) != (inside, escapes);
            (s.inside, s.escapes) = (inside, escapes);
            (changed, !std::mem::replace(&mut s.down, down) && down)
        };
        if changed && !app.get_loading() {
            self.set_keys();
        }
        // Only a click that starts outside counts, so something can still be dragged out.
        if shown && pressed && !app.get_near() {
            self.go("rest");
        }
        let idle = now.duration_since(self.s.borrow().touched);
        let waits = matches!(view.as_str(), "rest" | "ring" | "aim") || (view == "due" && !self.s.borrow().sample);
        // What comes by itself has its own time, so the open notch can close fast.
        let stay = match view.as_str() {
            // Others are waiting for their turn.
            "note" if !self.s.borrow().notices.is_empty() => note_stay.min(3.0),
            "note" | "due" => note_stay,
            _ => stay,
        };
        if !waits && idle > Duration::from_secs_f32(stay) || (view == "ring" && self.s.borrow().sample && idle > Duration::from_secs_f32(stay.max(4.0))) {
            if view != "note" || !self.next_notice() {
                self.go("rest");
            }
        } else if view == "rest" && !app.get_loading() {
            self.next_notice();
        }

        let time: SharedString = tasks::clock(Local::now().naive_local()).into();
        if app.get_time() != time {
            self.each(|a| a.set_time(time.clone()));
            if matches!(view.as_str(), "home" | "clock") {
                self.show_places();
            }
        }
        if matches!(view.as_str(), "home" | "clock") {
            self.show_clock();
        }
        if self.s.borrow().pill_ends.is_some_and(|end| now > end) {
            self.end_pill();
        }
        if view == "drop" && app.get_drop_step() == 0 {
            app.set_drop_over(self.target());
        }
        if view == "discord" && let Some(time) = self.s.borrow().call.as_ref().map(|c| c.1.elapsed()) && app.get_call_seconds() != time.as_secs() as i32 {
            app.set_call_seconds(time.as_secs() as i32);
            app.set_call_time(minutes(time));
        }
        self.film_time();
        self.run_timer(now);
        if slow {
            self.remind();
        }
        if self.s.borrow().unsaved.is_some_and(|u| u.elapsed() > Duration::from_millis(600)) {
            self.save_now();
        }
        let busy = self.tend_strip(front, &full) || near || view != "rest";
        self.tend_glass();
        busy
    }

    fn find_screens(&self, place_anyway: bool) {
        let found = screens::list();
        let mut state = self.s.borrow_mut();
        let s = &mut *state;
        let new = found != s.screens;
        if found.is_empty() {
            return;
        }
        s.screens = found;
        let chosen = s.screens.iter().position(|d| d.id == s.data.display).or_else(|| s.screens.iter().position(|d| d.main)).unwrap_or(0);
        if new || place_anyway {
            let size = |d: &Screen| ((d.area.right - d.area.left) as f32, (d.area.bottom - d.area.top) as f32);
            // One scale for all of them, so a big screen looks big next to a small one.
            let (wide, tall) = s.screens.iter().map(size).fold((0.0f32, 1.0f32), |a, b| (a.0 + b.0, a.1.max(b.1)));
            let fit = (200.0 / wide).min(48.0 / tall);
            let displays = list(s.screens.iter().map(|d| {
                let (w, h) = size(d);
                Display { name: d.name.as_str().into(), size: format!("{w} × {h}").into(), wide: (w * fit).max(18.0), tall: (h * fit).max(14.0) }
            }));
            self.each(|a| a.set_displays(displays.clone()));
            self.notch.global::<Settings>().set_display(chosen as i32);
            if let Some(desk) = self.desk() { desk.global::<Settings>().set_display(chosen as i32); }
        }
        let (screen, typing) = (s.screens[chosen].clone(), s.typing);
        if s.drag.is_some() {
            return;
        }
        let middle = Self::middle(&s.data, &screen);
        // Moving a window makes Windows call back into this program, so the state can't still be borrowed.
        drop(state);
        self.show_edges(&screen);
        let left = Self::left(&screen, middle);
        let (w, h) = ((ROOM.0 * screen.scale).round() as i32, (ROOM.1 * screen.scale).round() as i32);
        let Some(hwnd) = overlay::handle(self.notch.window()) else {
            // Not made yet, so this is where it will start.
            return self.notch.window().set_position(slint::PhysicalPosition::new(left, screen.area.top));
        };
        overlay::style(hwnd, true, typing);
        overlay::place(hwnd, RECT { left, top: screen.area.top, right: left + w, bottom: screen.area.top + h });
    }

    /// Half the open notch's width, and how far an island stays from the edges.
    fn open_size(data: &Data) -> (f32, f32) {
        (OPEN * data.big / 200.0, if data.shape == 0 { 0.0 } else { GAP })
    }

    fn middle(data: &Data, screen: &Screen) -> f32 {
        let (half, gap) = Self::open_size(data);
        spot::middle(data.spot, (screen.area.right - screen.area.left) as f32 / screen.scale, half, gap)
    }

    /// The window is kept around the middle of the open notch, in the screen's pixels.
    fn left(screen: &Screen, middle: f32) -> i32 {
        screen.area.left + ((middle - ROOM.0 / 2.0) * screen.scale).round() as i32
    }

    /// Tells the interface where the display ends, because in a corner the small notch lines up with that and not with the middle.
    fn show_edges(&self, screen: &Screen) {
        let (corner, left) = {
            let s = self.s.borrow();
            (if s.data.spot <= 0.0 { -1 } else if s.data.spot >= 1.0 { 1 } else { 0 }, ROOM.0 / 2.0 - Self::middle(&s.data, screen))
        };
        let app = self.app();
        app.set_corner(corner);
        app.set_edge_left(left);
        app.set_edge_right(left + (screen.area.right - screen.area.left) as f32 / screen.scale);
    }

    fn screen(&self) -> Option<Screen> {
        let s = self.s.borrow();
        s.screens.iter().find(|d| d.id == s.data.display).or_else(|| s.screens.iter().find(|d| d.main)).or(s.screens.first()).cloned()
    }

    fn grab(self: &Rc<Self>) {
        let Some(screen) = self.screen() else { return };
        {
            let s = &mut *self.s.borrow_mut();
            let at = s.drag.as_ref().map_or_else(|| Self::middle(&s.data, &screen), |d| d.at);
            s.drag = Some(Drag { held: true, moved: false, mouse: overlay::cursor().0, from: at, at });
        }
        let weak = Rc::downgrade(self);
        self.mover.start(TimerMode::Repeated, Duration::from_millis(8), move || {
            if let Some(n) = weak.upgrade() {
                n.glide(&screen);
            }
        });
    }

    /// The whole window moves, so the notch needs no redrawing on the way.
    fn glide(&self, screen: &Screen) {
        let (at, done) = {
            let s = &mut *self.s.borrow_mut();
            let Some(drag) = &mut s.drag else { return self.mover.stop() };
            // In case the release never arrives, such as when the PC locks.
            drag.held &= overlay::pressing();
            if drag.held {
                s.touched = Instant::now();
                let by = overlay::cursor().0 - drag.mouse;
                drag.moved |= by.abs() as f32 > 4.0 * screen.scale;
                if drag.moved {
                    let wide = (screen.area.right - screen.area.left) as f32 / screen.scale;
                    s.data.spot = spot::snap(drag.from + by as f32 / screen.scale, wide, Self::open_size(&s.data).0);
                }
            }
            let to = Self::middle(&s.data, screen);
            drag.at = if (to - drag.at).abs() < 0.5 { to } else { drag.at + (to - drag.at) * 0.35 };
            (drag.at, !drag.held && drag.at == to)
        };
        self.show_edges(screen);
        if let Some(hwnd) = overlay::handle(self.notch.window()) {
            let left = Self::left(screen, at);
            let (w, h) = ((ROOM.0 * screen.scale).round() as i32, (ROOM.1 * screen.scale).round() as i32);
            overlay::place(hwnd, RECT { left, top: screen.area.top, right: left + w, bottom: screen.area.top + h });
        }
        if done {
            self.mover.stop();
            self.s.borrow_mut().drag = None;
            self.changed();
        }
    }

    fn start_pan(self: &Rc<Self>, desk: bool) {
        let from = overlay::cursor();
        let desk_window = self.desk().filter(|_| desk);
        let (window, app) = desk_window.as_ref().map_or_else(|| (self.notch.window(), self.app()), |d| (d.window(), d.global()));
        let (spot, scale) = (window.position(), window.scale_factor());
        app.set_pan_works(false);
        app.set_pan_by(0.0);
        app.set_pan_x((from.0 - spot.x) as f32 / scale);
        app.set_pan_y((from.1 - spot.y) as f32 / scale);
        app.set_pan_on(true);
        self.s.borrow_mut().pan = Some(Pan { desk, from, since: Instant::now(), held: true, moved: false });
        let weak = Rc::downgrade(self);
        self.panner.start(TimerMode::Repeated, Duration::from_millis(8), move || if let Some(n) = weak.upgrade() { n.pan() });
    }

    fn pan(&self) {
        let desk = self.desk();
        let by = {
            let s = &mut *self.s.borrow_mut();
            let Some(pan) = &mut s.pan else { return self.panner.stop() };
            let desk = desk.as_ref().filter(|_| pan.desk);
            let window = desk.map_or(self.notch.window(), |d| d.window());
            let away = (overlay::cursor().1 - pan.from.1) as f32 / window.scale_factor();
            let past = (away.abs() - 10.0).max(0.0);
            pan.moved |= past > 0.0;
            let down = overlay::middle_pressed();
            let over = if pan.held { !down && (pan.moved || pan.since.elapsed() > Duration::from_millis(350)) } else { down || overlay::pressing() };
            pan.held &= down;
            if !pan.desk {
                s.touched = Instant::now();
            }
            (!over).then_some(away.signum() * (past * 0.03 + past * past * 0.0003))
        };
        let on_desk = self.s.borrow().pan.as_ref().is_some_and(|p| p.desk);
        let app = desk.as_ref().filter(|_| on_desk).map_or_else(|| self.app(), |d| d.global());
        // Nothing on this page answered the first steps, so there is nothing to scroll.
        let idle = self.s.borrow().pan.as_ref().is_some_and(|p| p.since.elapsed() > Duration::from_millis(120)) && !app.get_pan_works();
        match by {
            Some(by) if !idle => {
                app.set_pan_by(by);
                app.set_pan_step(app.get_pan_step() ^ 1);
            }
            _ => self.end_pan(),
        }
    }

    fn end_pan(&self) {
        self.panner.stop();
        self.s.borrow_mut().pan = None;
        self.each(|a| a.set_pan_on(false));
    }

    /// The middle button never reaches the interface, and neither does the click that ends the scrolling.
    fn pan_button(self: &Rc<Self>, desk: bool, event: &WindowEvent) -> EventResult {
        let WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } = event else { return EventResult::Propagate };
        if self.s.borrow().pan.is_some() {
            self.end_pan();
            return EventResult::PreventDefault;
        }
        if *button != MouseButton::Middle {
            return EventResult::Propagate;
        }
        self.start_pan(desk);
        EventResult::PreventDefault
    }

    fn start_typing(&self) {
        let Some(hwnd) = overlay::handle(self.notch.window()) else { return };
        {
            let s = &mut *self.s.borrow_mut();
            if s.typing {
                return;
            }
            s.typing = true;
            s.before_typing = overlay::in_front();
            s.front = hwnd;
        }
        overlay::style(hwnd, false, true);
        overlay::bring_to_front(hwnd);
    }

    /// Hands the keyboard back to whatever had it, if the notch still has it.
    fn stop_typing(&self, hand_back: bool) {
        let (was, before) = { let s = &mut *self.s.borrow_mut(); (std::mem::take(&mut s.typing), s.before_typing) };
        if was && hand_back && overlay::handle(self.notch.window()) == Some(overlay::in_front()) {
            overlay::bring_to_front(before);
        }
    }

    // ---- To-dos, reminders and the timer ----

    fn show_tasks(&self) {
        let (now, s) = (Local::now().naive_local(), self.s.borrow());
        let row = |t: &Item| Task { text: t.text.as_str().into(), at: t.when(now).into(), done: t.done };
        self.each(|app| {
            app.set_tasks(list(s.tasks.iter().map(row)));
            app.set_next_tasks(list(s.tasks.iter().filter(|t| !t.done).take(7).map(row)));
        });
    }

    fn remind(&self) {
        let now = Local::now().naive_local();
        let found = {
            let s = self.s.borrow();
            if !s.data.reminders || s.reminding.is_some() || matches!(self.app().get_view().as_str(), "ring" | "aim") {
                return;
            }
            tasks::due(&s.tasks, now).map(|i| (i, s.tasks[i].text.clone(), s.tasks[i].when(now)))
        };
        if let Some((i, text, at)) = found {
            self.go("due");
            self.app().set_reminder(text.into());
            self.app().set_reminder_at(at.into());
            self.s.borrow_mut().reminding = Some(i);
        }
    }

    fn end_reminder(&self, snooze: bool) {
        let ended = self.s.borrow_mut().reminding.take();
        if let Some(i) = ended {
            if let Some(task) = self.s.borrow_mut().tasks.get_mut(i) {
                if snooze {
                    task.due = Some(Local::now().naive_local() + TimeDelta::minutes(10));
                } else {
                    task.done = true;
                }
            }
            self.changed();
            self.show_tasks();
        }
        self.go("rest");
    }

    fn show_timer(&self) {
        let (now, s) = (Instant::now(), self.s.borrow());
        let digits = s.focus.digits(now);
        self.each(|app| {
            if app.get_clock().iter().ne(digits) || app.get_timer_left().is_empty() {
                app.set_clock(list(digits));
                app.set_timer_left(format!("{}:{}{}", digits[0] * 10 + digits[1], digits[2], digits[3]).into());
                app.set_timer_part(s.focus.part(now));
            }
            app.set_timer_on(s.focus.on());
            app.set_timer_minutes(s.data.focus as i32);
        });
    }

    fn run_timer(&self, now: Instant) {
        let over = self.s.borrow_mut().focus.finished(now);
        if over {
            self.go("due");
            self.s.borrow_mut().sample = true;
            self.app().set_reminder("Focus time is over".into());
            self.app().set_reminder_at("".into());
        }
        if over || (matches!(self.app().get_view().as_str(), "focus" | "rest" | "home") || self.strip.get().is_some()) && self.s.borrow().focus.on() {
            self.show_timer();
        }
    }

    // ---- Clipboard and files ----

    fn show_games(&self) {
        let size = self.dots(48.0, 48.0);
        let s = self.s.borrow();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let (filter, own) = (s.data.game_filter, &s.data.games_hidden);
        let tile = self.dots(66.0, 96.0);
        self.app().set_recent_games(list(s.games.iter().filter(|(g, _)| g.listed(crate::steam::ALL, own, now)).take(8).map(|(g, cover)| {
            let (has_cover, cover) = sharp(cover, tile, true);
            Game { name: g.name.as_str().into(), detail: g.detail().into(), tint: tint(&g.name), has_cover, cover, starting: false, id: g.id as i32, hidden: false }
        })));
        self.each(|app| {
            app.set_any_games(!s.games.is_empty());
            app.set_game_filter(filter);
            app.set_games(list(s.games.iter().filter(|(g, _)| g.listed(filter, own, now)).map(|(g, cover)| {
                let (has_cover, cover) = sharp(cover, size, true);
                Game { name: g.name.as_str().into(), detail: g.detail().into(), tint: tint(&g.name), has_cover, cover, starting: false, id: g.id as i32, hidden: g.is_hidden(own) }
            })));
        });
    }

    fn show_clips(&self) {
        let s = self.s.borrow();
        self.app().set_clips(list(s.clips.iter().map(|(c, at)| ClipItem { age: tasks::ago(at.elapsed()).into(), text: c.split_whitespace().take(40).collect::<Vec<_>>().join(" ").into(), copied: false })));
        self.app().set_clips_paused(s.clips_paused);
    }

    /// How many of the screen's pixels this much of the open notch takes.
    fn dots(&self, w: f32, h: f32) -> (f32, f32) {
        let by = self.notch.window().scale_factor() * self.s.borrow().data.big / 100.0;
        (w * by, h * by)
    }

    fn app_items(&self, found: &[shell::Found]) -> ModelRc<AppItem> {
        let size = self.dots(32.0, 32.0);
        let s = self.s.borrow();
        list(found.iter().map(|a| {
            let (has_icon, icon) = sharp(&a.icon, size, false);
            AppItem { name: a.name.as_str().into(), initial: initial(&a.name), tint: tint(&a.name), has_icon, icon, id: a.id.as_str().into(), favorite: s.data.pinned.contains(&a.id) }
        }))
    }

    /// Pins an app in the notch, or takes the pin out.
    fn pin(&self, id: &str) {
        let pinned = {
            let pinned = &mut self.s.borrow_mut().data.pinned;
            if pinned.iter().any(|p| p == id) { pinned.retain(|p| p != id) } else if pinned.len() < 6 { pinned.push(id.into()) } else { return }
            pinned.clone()
        };
        self.changed();
        let rows = self.app().get_apps();
        for (i, row) in rows.iter().enumerate().filter(|(_, r)| r.id == id) {
            rows.set_row_data(i, AppItem { favorite: !row.favorite, ..row });
        }
        let _ = self.ask.send(Ask::Pinned(pinned));
    }

    fn file(&self, i: i32) -> Option<PathBuf> {
        self.s.borrow().files.get(i as usize).map(|f| f.0.clone())
    }

    fn keep(&self, paths: &[PathBuf]) {
        {
            let files = &mut self.s.borrow_mut().files;
            files.retain(|f| !paths.contains(&f.0));
            files.splice(0..0, paths.iter().map(|p| (p.clone(), None)));
            files.truncate(20);
        }
        self.changed();
        self.show_files();
        for path in paths {
            let _ = self.ask.send(Ask::FileIcon(path.clone()));
        }
    }

    /// The target under the mouse: keep, copy or convert.
    fn target(&self) -> i32 {
        let (spot, scale) = (self.notch.window().position(), self.notch.window().scale_factor());
        let at = (overlay::cursor().0 - spot.x) as f32 / scale - self.notch.get_body_left();
        ((at * 3.0 / self.notch.get_body_width()) as i32).clamp(0, 2)
    }

    /// Windows names the files one by one, both when they come over the notch and when they are let go.
    fn file_over(&self, path: &Path) {
        // On its own page a file can only be meant for the shelf.
        let app = self.app();
        if app.get_view() == "files" {
            return;
        }
        if app.get_view() != "drop" || app.get_drop_step() != 0 {
            app.set_drop_step(0);
            self.go("drop");
        }
        let s = &mut *self.s.borrow_mut();
        s.hovering.push(path.into());
        app.set_drop_name(convert::called(&s.hovering).into());
        app.set_drop_kinds(list(convert::choices(&s.hovering).into_iter().map(Into::into)));
    }

    fn files_gone(&self) {
        self.s.borrow_mut().hovering.clear();
        if self.app().get_view() == "drop" && self.app().get_drop_step() == 0 {
            self.go("rest");
        }
    }

    fn file_dropped(self: &Rc<Self>, path: &Path) {
        let first = { let s = &mut *self.s.borrow_mut(); s.hovering.clear(); s.dropped.push(path.into()); s.dropped.len() == 1 };
        if first {
            let (weak, target) = (Rc::downgrade(self), if self.app().get_view() == "files" { 0 } else { self.target() });
            Timer::single_shot(Duration::ZERO, move || if let Some(n) = weak.upgrade() { n.files_dropped(target) });
        }
    }

    fn files_dropped(&self, target: i32) {
        let files = self.s.borrow().dropped.clone();
        let app = self.app();
        if target == 2 && !convert::choices(&files).is_empty() {
            self.s.borrow_mut().touched = Instant::now();
            return app.set_drop_step(1);
        }
        self.s.borrow_mut().dropped.clear();
        match target {
            0 => { self.keep(&files); self.go("files") }
            1 => {
                let done = shell::copy_files(&files);
                self.go("rest");
                self.pop("copied", pills::Words { name: convert::called(&files), state: if done { "Copied" } else { "Not copied" }.into(), on: done, part: 0.0 }, 2500);
            }
            _ => { self.s.borrow_mut().touched = Instant::now(); app.set_drop_step(3) }
        }
    }

    fn convert(&self, to: String) {
        let files = std::mem::take(&mut self.s.borrow_mut().dropped);
        let app = self.app();
        app.set_drop_step(2);
        app.set_drop_part(0.0);
        self.s.borrow_mut().touched = Instant::now();
        std::thread::spawn(move || {
            let count = files.len();
            let made: Vec<PathBuf> = files.iter().enumerate().filter_map(|(i, file)| {
                let tell = move |part: f32| on_ui(move |n| n.app().set_drop_part((i as f32 + part) / count as f32));
                let made = transform(file, &to, tell);
                on_ui(move |n| n.app().set_drop_part((i + 1) as f32 / count as f32));
                made
            }).collect();
            on_ui(move |n| n.converted(made, count));
        });
    }

    /// Anything that was made goes on the shelf, also if the notch has closed in the meantime.
    fn converted(&self, made: Vec<PathBuf>, asked: usize) {
        let app = self.app();
        let watching = app.get_view() == "drop" && app.get_drop_step() == 2;
        self.keep(&made);
        if watching && made.len() == asked {
            self.go("files");
        } else if watching {
            self.s.borrow_mut().touched = Instant::now();
            app.set_drop_step(3);
        } else if app.get_view() == "rest" {
            let all = made.len() == asked;
            self.pop("copied", pills::Words { name: if all { convert::called(&made) } else { app.get_drop_name().into() }, state: if all { "Ready" } else { "Not converted" }.into(), on: all, part: 0.0 }, 2500);
        }
    }

    fn show_files(&self) {
        let size = self.dots(92.0, 58.0);
        self.app().set_files(list(self.s.borrow().files.iter().map(|(path, pixels)| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let (has_icon, icon) = sharp(pixels, size, false);
            ShelfFile { name: name.as_ref().into(), tint: if has_icon { Color::default() } else { tint(&name) }, has_icon, icon }
        })));
    }

    // ---- Keybinds ----

    fn set_keys(&self) {
        let Some(listener) = &self.keys else { return };
        self.s.borrow_mut().round += 1;
        let (app, s) = (self.app(), self.s.borrow());
        // While new keys are being recorded, the old ones must reach the dialog instead of setting something off.
        let recording = s.recording.as_ref().is_some_and(|r| r.trying.is_none());
        listener.set(s.round, keys::ALL.iter().enumerate().map(|(i, (id, ..))| Wanted {
            codes: if recording || s.data.binds_off.contains(*id) { None } else { keys::codes(s.bind(i)) },
            live: match *id {
                "mute" => app.get_in_call(),
                "answer" | "decline" => app.get_view() == "ring",
                "clip" => app.get_clip_ready(),
                // Most apps use these keys themselves, so they are only taken while the person is in this one.
                "restart" => s.inside,
                _ => true,
            },
        }).chain([Wanted { codes: Some((0, 0x1B)), live: s.escapes && !recording }]).collect()); // Escape, which can't be changed
    }

    fn show_binds(&self) {
        let s = self.s.borrow();
        let app = self.app();
        app.set_binds(list(keys::ALL.iter().enumerate().map(|(i, (id, name, usual))| Bind { id: (*id).into(), name: (*name).into(), keys: s.bind(i).into(), caps: list(s.bind(i).split(" + ").map(SharedString::from).collect::<Vec<_>>()), changed: s.bind(i) != *usual, on: !s.data.binds_off.contains(*id) })));
        self.app().set_answer_keys(if s.data.binds_off.contains("answer") { "" } else { s.bind(keys::ALL.iter().position(|k| k.0 == "answer").unwrap_or(0)) }.into());
        app.set_bind_open(s.recording.is_some());
        app.set_bind_note(s.taken.first().map(|i| format!("Another app already uses {}", s.bind(*i))).unwrap_or_default().into());
        self.tell_desk();
    }

    fn record(&self, id: &str) {
        let Some(id) = keys::ALL.iter().position(|k| k.0 == id) else { return };
        self.s.borrow_mut().recording = Some(Recording { id, pressed: None, trying: None });
        let app = self.app();
        app.set_bind_name(keys::ALL[id].1.into());
        app.set_bind_error("".into());
        self.show_binds();
        self.set_keys();
    }

    fn stop_recording(&self) {
        if self.s.borrow_mut().recording.take().is_some() {
            self.show_binds();
            self.set_keys();
        }
    }

    fn bind_key(&self, text: &str, ctrl: bool, alt: bool, shift: bool) {
        use slint::platform::Key;
        let is = |k: Key| SharedString::from(k) == text;
        if is(Key::Escape) && !(ctrl || alt || shift) {
            return self.stop_recording();
        }
        if [Key::Shift, Key::ShiftR, Key::Control, Key::ControlR, Key::Alt, Key::AltGr, Key::Meta, Key::MetaR].into_iter().any(is) {
            return;
        }
        if let Some(r) = &mut self.s.borrow_mut().recording {
            r.pressed = Some(keys::read(text, ctrl, alt, shift));
        }
    }

    /// The keys are only taken once they are let go, or the new shortcut would go off straight away.
    fn bind_release(&self) {
        let Some((id, pressed)) = self.s.borrow_mut().recording.as_mut().and_then(|r| Some((r.id, r.pressed.take()?))) else { return };
        let why = match pressed {
            Err(why) => why.to_string(),
            Ok(keys) => {
                let used = { let s = self.s.borrow(); (0..keys::ALL.len()).find(|i| *i != id && s.bind(*i) == keys) };
                match used {
                    Some(i) => format!("{keys} is already used for {}.", keys::ALL[i].1),
                    None => return self.try_bind(id, keys),
                }
            }
        };
        self.app().set_bind_error(why.into());
        self.tell_desk();
    }

    /// Goes through the same checks as choosing new keys, and opens the dialog if they can't be used.
    fn reset_bind(&self, id: usize) {
        self.record(keys::ALL[id].0);
        if let Some(r) = &mut self.s.borrow_mut().recording {
            r.pressed = Some(Ok(keys::ALL[id].2.into()));
        }
        self.bind_release();
    }

    fn try_bind(&self, id: usize, keys: String) {
        {
            let s = &mut *self.s.borrow_mut();
            let (name, _, usual) = keys::ALL[id];
            let old = if keys == usual { s.data.binds.remove(name) } else { s.data.binds.insert(name.into(), keys) };
            // Choosing new keys for a shortcut that is off also turns it on.
            s.data.binds_off.remove(name);
            s.recording = Some(Recording { id, pressed: None, trying: Some(old) });
        }
        self.set_keys();
    }

    /// Windows has answered which shortcuts another app already owns.
    fn keys_taken(&self, taken: Vec<usize>) {
        let trying = self.s.borrow_mut().recording.as_mut().and_then(|r| Some((r.id, r.trying.take()?)));
        self.s.borrow_mut().taken = taken.iter().copied().filter(|i| *i < keys::ALL.len()).collect();
        if let Some((id, old)) = trying {
            if taken.contains(&id) {
                {
                    let s = &mut *self.s.borrow_mut();
                    s.taken.retain(|i| *i != id);
                    match old {
                        Some(old) => s.data.binds.insert(keys::ALL[id].0.into(), old),
                        None => s.data.binds.remove(keys::ALL[id].0),
                    };
                }
                self.app().set_bind_error("Another app already uses those keys. Try different ones.".into());
                self.tell_desk();
                self.set_keys();
            } else {
                self.s.borrow_mut().recording = None;
                self.changed();
            }
        }
        self.show_binds();
    }

    fn pressed(self: &Rc<Self>, heard: Heard) {
        match heard {
            Heard::Key(i) => match keys::ALL.get(i).map(|k| k.0) {
                Some("open") if self.app().get_view() == "rest" => self.open(),
                Some("open") => self.go("rest"),
                Some("restart") => self.restart(),
                Some("record") => self.film_key(self.app().get_playing_game()),
                None if self.app().get_view() == "aim" => self.end_film(false),
                None => { self.open_card(""); self.go("rest"); }
                _ => {}
            },
            Heard::Copied(text) => {
                {
                    let s = &mut *self.s.borrow_mut();
                    if s.clips_paused || s.copied.take().as_ref() == Some(&text) {
                        return;
                    }
                    s.clips.retain(|c| c.0 != text);
                    s.clips.push_front((text, Instant::now()));
                    s.clips.truncate(20);
                }
                self.show_clips();
            }
            Heard::Saw(seen) => self.saw(seen),
            Heard::Taken(round, taken) => if round == self.s.borrow().round { self.keys_taken(taken) },
        }
    }

    // ---- Lyrics ----

    /// Keeps the lyrics in step with the song, and fetches them for a new one.
    fn follow(&self, song: &Song) {
        let fetch = {
            let s = &mut *self.s.borrow_mut();
            s.song = Some((song.clone(), Instant::now()));
            let name = (song.title.clone(), song.artist.clone());
            // Some players say how long a song is a moment after they start it.
            let new = s.data.lyrics && !song.length.is_zero() && s.words_for != name;
            if new {
                s.words_for = name;
                s.words.clear();
            }
            new
        };
        if fetch {
            let song = song.clone();
            std::thread::spawn(move || {
                unsafe {
                    let _ = RoInitialize(RO_INIT_MULTITHREADED);
                }
                let words = media::words(&song.title, &song.artist, song.length).unwrap_or_default();
                on_ui(move |n| {
                    {
                        let s = &mut *n.s.borrow_mut();
                        if s.words_for != (song.title, song.artist) {
                            return;
                        }
                        s.words = words;
                    }
                    n.sing();
                });
            });
        }
        self.sing();
        if !self.singer.running() {
            self.singer.start(TimerMode::Repeated, Duration::from_millis(40), || if let Some(n) = nova() { n.sing() });
        }
    }

    fn sing(&self) {
        let (app, s) = (self.app(), self.s.borrow());
        let Some((song, read)) = s.song.as_ref().filter(|_| s.data.lyrics) else { return self.singer.stop() };
        if !song.playing || app.get_tucked() || !matches!(app.get_view().as_str(), "rest" | "music") {
            self.singer.stop();
        }
        let now = song.at + if song.playing { read.elapsed() } else { Duration::ZERO };
        let sung = lyrics::sung(&s.words, now);
        // Before the first line and between verses there is nothing to sing, so the song's name stands in.
        let (text, part) = match sung.map(|(i, part)| (&s.words[i].text, part)) {
            Some((text, part)) if !text.is_empty() => (text, part),
            _ => (&song.title, 1.0),
        };
        if app.get_lyric() != text {
            app.set_lyric(text.into());
            app.set_lyric_turn(!app.get_lyric_turn());
        }
        app.set_lyric_part(part);
        app.set_lyric_next(s.words[sung.map_or(0, |(i, _)| i + 1)..].iter().find(|l| !l.text.is_empty()).map_or("", |l| &l.text).into());
        app.set_lyrics_found(!s.words.is_empty());
    }

    // ---- Spotify ----

    fn heard_spotify(&self, news: spotify::News) {
        match news {
            spotify::News::Ready(ready, why) => {
                self.looked.take();
                self.each(|a| {
                    a.set_spotify_ready(ready);
                    a.set_spotify_waiting(false);
                    a.set_spotify_hint(why.into());
                });
            }
            spotify::News::Waiting => self.each(|a| a.set_spotify_waiting(true)),
            spotify::News::Now(now) => {
                let known = now.is_some();
                let now = now.unwrap_or_default();
                let next = list(now.next.iter().map(|(title, artist)| Track { title: title.into(), artist: artist.into() }));
                let speakers = list(now.speakers.iter().take(3).map(|s| Speaker { id: (&s.id).into(), name: (&s.name).into(), active: s.active }));
                self.each(|a| {
                    a.set_spotify_now(known);
                    a.set_liked(now.liked);
                    a.set_up_next(next.clone());
                    a.set_speakers(speakers.clone());
                });
                self.track.replace(now.uri);
            }
        }
    }

    /// Asks Spotify about the song once, when it is another one or its page just opened.
    fn look_at(&self, song: &str) {
        let app = self.app();
        if app.get_view() != "music" {
            self.looked.take();
        } else if app.get_more_music() && *self.looked.borrow() != song {
            self.looked.replace(song.into());
            let ask = self.spotify.clone();
            // Spotify's website hears of a new song a moment after Windows.
            Timer::single_shot(Duration::from_millis(800), move || { let _ = ask.send(spotify::Ask::Look); });
        }
    }

    // ---- Discord ----

    fn heard_discord(&self, news: discord::News) {
        match news {
            discord::News::State(state) => {
                let (title, hint) = match &state {
                    Link::Closed => ("Discord isn't open", "Calls show up here once it is"),
                    Link::Ask(why) => ("Connect Discord", if why.is_empty() { "See your calls, and mute or leave from here" } else { why }),
                    Link::Waiting => ("Say yes in Discord", "It asks whether Nova Desk may see your calls"),
                    Link::In => ("You are not in a call", "Join one in Discord and it shows up here"),
                    Link::Lost => ("Reconnecting to Discord", "This can take half a minute"),
                };
                self.each(|a| {
                    a.set_call_title(title.into());
                    a.set_call_hint(hint.into());
                    a.set_call_ready(state == Link::In);
                    a.set_call_ask(matches!(state, Link::Ask(_)));
                    a.set_call_left(false);
                });
            }
            discord::News::Left => { let _ = fs::remove_file(call_file()); }
            discord::News::Call(call, [muted, deafened, sharing]) => {
                {
                    let s = &mut *self.s.borrow_mut();
                    let since = s.call.take().zip(call.as_ref()).filter(|(old, new)| old.0.id == new.id).map(|(old, _)| old.1);
let fresh = call.as_ref().filter(|_| since.is_none()).map(|c| keep_call(&c.id, None));
                    s.call = call.map(|c| (c, since.or(fresh).unwrap_or_else(Instant::now)));
                }
                let here = self.s.borrow().call.as_ref().map(|(c, since)| {
                    let more = if c.members.len() > SHOWN { format!("{}, {} people", c.name, c.members.len()) } else { c.name.clone() };
                    (more, since.elapsed())
                });
                self.each(|a| {
                    if let Some((name, time)) = &here {
                        a.set_call_name(name.into());
                        a.set_call_time(minutes(*time));
                        a.set_call_seconds(time.as_secs() as i32);
                        a.set_call_left(true);
                    }
                    a.set_in_call(here.is_some());
                    a.set_muted(here.is_some() && muted);
                    a.set_deafened(here.is_some() && deafened);
                    a.set_sharing(here.is_some() && sharing);
                });
                if here.is_none() && self.app().get_view() == "share" {
                    self.go("discord");
                }
                self.show_people();
            }
            discord::News::NoShare(why) => {
                self.s.borrow_mut().notices.push_back((Instant::now(), notices::Notice { app: "Discord".into(), title: "Screen sharing didn't start".into(), text: why.into(), ..Default::default() }));
                self.next_notice();
            }
            discord::News::Pick => shell::show_discord(),
            discord::News::Messages(on) => {
                self.s.borrow_mut().chats = on;
                self.watch_notices();
            }
            discord::News::NoMessages(why) => {
                for set in [Some(self.notch.global::<Settings>()), self.desk().as_ref().map(|d| d.global::<Settings>())].into_iter().flatten() {
                    set.set_messages(false);
                }
                self.changed();
                self.s.borrow_mut().notices.push_back((Instant::now(), notices::Notice { app: "Discord".into(), title: "Messages stay with Windows".into(), text: why.into(), ..Default::default() }));
                self.next_notice();
            }
            discord::News::Message(message, face) => self.heard_message(message, face),
            discord::News::Face(id, name, pixels) => {
                if pixels.is_some() {
                    let scale = self.notch.window().scale_factor();
                    let [large, small] = [64.0, 26.0].map(|size| sharp(&pixels, (size * scale, size * scale), true).1);
                    self.s.borrow_mut().faces.insert(id, (name, large, small));
                    self.show_people();
                }
            }
        }
    }

    /// Changes only the faces that are different, so that the others don't start over.
    fn show_people(&self) {
        let s = self.s.borrow();
        let now: Vec<Person> = s.call.iter().flat_map(|c| c.0.members.iter().take(SHOWN)).map(|m| {
            let face = s.faces.get(&m.id).filter(|f| Some(&f.0) == m.avatar.as_ref());
            Person {
                name: m.name.as_str().into(), initial: initial(&m.name), tint: tint(&m.name), me: m.me, speaking: m.speaking, muted: m.muted, deafened: m.deafened,
                has_face: face.is_some(), face: face.map(|f| f.1.clone()).unwrap_or_default(), small: face.map(|f| f.2.clone()).unwrap_or_default(),
            }
        }).collect();
        drop(s);
        let old = self.app().get_people();
        if old.row_count() != now.len() || now.is_empty() {
            let rows = list(now);
            self.each(|a| a.set_people(rows.clone()));
            return;
        }
        for (i, person) in now.into_iter().enumerate() {
            if old.row_data(i).as_ref() != Some(&person) {
                old.set_row_data(i, person);
            }
        }
    }

    // ---- News from the worker ----

    fn hear(&self, news: News) {
        let app = self.app();
        match news {
            News::Jarvis(open, installed) => {
                self.each(|app| {
                    app.set_jarvis_open(open);
                    app.set_jarvis_installed(installed);
                });
            }
            News::Song(None) => {
                self.each(|a| a.set_has_song(false));
                self.s.borrow_mut().song = None;
            }
            News::Song(Some(song)) => {
                self.follow(&song);
                let (title, artist): (SharedString, SharedString) = (song.title.into(), song.artist.into());
                self.each(|app| {
                    app.set_has_song(true);
                    app.set_song_spotify(song.spotify);
                    let [next, back, shuffle, repeat, seek] = song.can;
                    app.set_can_next(next);
                    app.set_can_back(back);
                    app.set_can_shuffle(shuffle);
                    app.set_can_repeat(repeat);
                    app.set_can_seek(seek);
                    app.set_song(title.clone());
                    app.set_artist(artist.clone());
                    app.set_playing(song.playing);
                    app.set_shuffle(song.shuffle);
                    app.set_repeat(song.repeat);
                    app.set_song_part(if song.length.is_zero() { 0.0 } else { song.at.as_secs_f32() / song.length.as_secs_f32() });
                    app.set_song_at(minutes(song.at));
                    app.set_song_length(minutes(song.length));
                });
                self.look_at(&title);
            }
            News::Mic(off) => app.set_mic_off(off),
            News::Cover(pixels) => {
                let (has, image) = picture(&pixels);
                let [one, two] = pixels.as_ref().map(tones::main).unwrap_or_default();
                let scale = self.notch.window().scale_factor() * 26.0;
                let (_, small) = sharp(&pixels, (scale, scale), true);
                self.each(|app| {
                    app.set_cover(image.clone());
                    app.set_small_cover(small.clone());
                    app.set_has_cover(has);
                    app.set_cover_one(one);
                    app.set_cover_two(two);
                });
            }
            News::Mix(mix) => {
                // Changed in place, so a slider being dragged isn't pulled out from under the mouse.
                let old = app.get_mix();
                let same = old.row_count() == mix.len() && old.iter().zip(&mix).all(|(a, b)| a.name == b.0);
                if same {
                    for (i, (_, value, _)) in mix.into_iter().enumerate() {
                        if let Some(row) = old.row_data(i).filter(|o| o.value != value) { old.set_row_data(i, Mix { value, ..row }) }
                    }
                } else {
                    let size = self.dots(26.0, 26.0);
                    app.set_mix(list(mix.into_iter().map(|(name, value, icon)| {
                        let (has_icon, icon) = sharp(&icon, size, false);
                        Mix { name: name.into(), value, has_icon, icon }
                    })));
                }
            }
            News::Levels(now) => {
                let old = app.get_levels();
                if old.row_count() == now.len() {
                    now.into_iter().enumerate().for_each(|(i, l)| if old.row_data(i) != Some(l) { old.set_row_data(i, l) });
                } else {
                    app.set_levels(list(now));
                }
            }
            News::Apps(found) => {
                app.set_apps_loading(false);
                app.set_apps(self.app_items(&found));
            }
            News::Chats(found) => self.show_chats(&found),
            News::Running(found) => app.set_running(self.app_items(&found)),
            News::Pinned(found) => app.set_favorites(self.app_items(&found)),
            News::Load(gauges) => app.set_gauges(readings(gauges)),
            News::Small(gauges) => {
                let gauges = readings(gauges);
                // The PC page has its own, which are read more often.
                let home = (app.get_view() != "pc").then(|| self.app());
                home.into_iter().for_each(|a| a.set_gauges(gauges.clone()));
                self.each_strip(|a| a.set_gauges(gauges.clone()));
            }
            News::Drives(drives) => self.show_drives(&drives),
            News::Batteries(found) => self.show_batteries(found),
            News::Games(games) => {
                self.s.borrow_mut().games = games;
                self.show_games();
            }
            News::FileIcon(path, pixels) => {
                if let Some(file) = self.s.borrow_mut().files.iter_mut().find(|f| f.0 == path) {
                    file.1 = pixels;
                }
                self.show_files();
            }
        }
    }

    // ---- The look of Windows itself ----

    /// Reads what Windhawk has. `note` is left for the person to read, if there is something to say.
    fn see_looks(&self, note: Option<&str>) {
        let found = windhawk::look();
        let app = self.app();
        app.set_look_ready(found.windhawk);
        {
            let look = &mut self.s.borrow_mut().look;
            // Until Nova Desk has changed something, whatever is there is the person's own, even if it matches a look.
            look.found = found.look.filter(|l| looks::still(*l, &found.mods));
            look.pick = look.found;
            look.on = std::array::from_fn(|i| found.mods[i].on);
            look.own = std::array::from_fn(|i| found.before[i].filter(|_| look.found.is_some()).unwrap_or(look.on[i]));
            look.now = found.mods;
            // Somebody who turned on light mode after picking a look only has to press Apply.
            let broken = look.found.is_some() && looks::fit(&mut look.on, desktop::light());
            let own = look.own.contains(&true);
            app.set_looks(list([if own { "Custom" } else { "Original" }].into_iter().chain(LOOKS).map(SharedString::from)));
            app.set_look_note(note.unwrap_or(match look.found {
                _ if broken => "See-through windows makes apps unreadable in Windows' light mode. Press Apply to switch it off.",
                Some(_) => "Some games with anti-cheat may not like Windhawk.",
                None if own => "These are your own Windhawk settings. Try any look, and Custom brings them back.",
                None if !found.windhawk => "This also installs Windhawk, the free app that does the restyling. Some games with anti-cheat may not like it.",
                None => "Pick a look to start. Nothing changes until you press Apply.",
            }).into());
        }
        self.show_looks();
    }

    fn show_looks(&self) {
        let s = self.s.borrow();
        let (look, app, light) = (&s.look, self.app(), desktop::light());
        app.set_look(look.pick.map_or(0, |p| p as i32 + 1));
        app.set_look_changed(look.pick != look.found || look.now.iter().zip(look.on).any(|(n, on)| n.on != on));
        app.set_look_parts(list(PIECES.iter().enumerate().map(|(i, p)| LookPart {
            name: p.name.into(), detail: if light && i == looks::DARK_ONLY { "Only works in Windows' dark mode" } else { p.what }.into(), on: look.on[i],
        })));
        self.tell_desk();
    }

    /// Windows asks for permission once, then another copy of Nova Desk does the work.
    fn change_looks(&self, job: Job) {
        let app = self.app();
        app.set_look_busy(true);
        if !self.app().get_look_ready() {
            app.set_look_note("Installing Windhawk and the look. This can take a few minutes.".into());
        } else if self.s.borrow().look.now.iter().zip(job.on).any(|(n, on)| on && !n.installed) {
            app.set_look_note("Downloading what this look needs.".into());
        }
        self.tell_desk();
        std::thread::spawn(move || {
            let done = windhawk::ask(&job);
            on_ui(move |n| {
                n.app().set_look_busy(false);
                n.tell_desk();
                n.see_looks(match done {
                    Ok(()) => None,
                    Err(windhawk::Trouble::Declined) => Some("Nothing changed, because Windows wasn't given permission."),
                    Err(windhawk::Trouble::SomeMissing) => Some("Some parts couldn't be downloaded. Check your internet, then press Apply again."),
                    Err(windhawk::Trouble::NoWindhawk) => Some("Windhawk couldn't be installed. Check your internet, then try again."),
                    Err(windhawk::Trouble::Refused) => Some("Windows wouldn't let those settings change."),
                });
            });
        });
    }

    // ---- The app window ----

    fn open_desk(self: &Rc<Self>) {
        if self.desk().is_none() {
            let Some(desk) = self.make_desk() else { return };
            if let Some(size) = self.desk_size.get() {
                desk.window().set_size(size);
            }
            let _ = desk.show();
            // In the middle of the main display, not wherever Windows happens to drop it.
            let spot = self.s.borrow().screens.iter().find(|d| d.main).map(|d| {
                let (w, h) = self.desk_size.get().map_or(((800.0 * d.scale) as i32, (600.0 * d.scale) as i32), |s| (s.width as i32, s.height as i32));
                slint::PhysicalPosition::new((d.area.left + d.area.right - w) / 2, (d.area.top + d.area.bottom - h) / 2)
            });
            if let Some(spot) = spot {
                desk.window().set_position(spot);
            }
            // Windows only has it after this turn of the event loop.
            Timer::single_shot(Duration::ZERO, || if let Some(n) = nova() { n.raise_desk() });
        }
        self.raise_desk();
    }

    /// Opens the app window on this panel.
    fn show_panel(self: &Rc<Self>, panel: &str) {
        self.each(|a| a.set_panel(panel.into()));
        self.open_desk();
    }

    fn raise_desk(&self) {
        if let Some(desk) = self.desk() && let Some(hwnd) = overlay::handle(desk.window()) {
            desk.window().with_winit_window(|w| w.set_minimized(false));
            overlay::bring_to_front(hwnd);
        }
    }

    fn make_desk(self: &Rc<Self>) -> Option<Rc<DeskWindow>> {
        MAKING_DESK.set(true);
        let desk = DeskWindow::new();
        MAKING_DESK.set(false);
        let desk = Rc::new(desk.ok()?);
        let weak = Rc::downgrade(self);
        desk.window().on_close_requested(move || {
            if let Some(n) = weak.upgrade() { n.close_desk(); }
            CloseRequestResponse::KeepWindowShown
        });
        let weak = Rc::downgrade(self);
        desk.window().on_winit_window_event(move |_, event| weak.upgrade().map_or(EventResult::Propagate, |n| n.pan_button(true, event)));
        desk.global::<App>().set_panel(self.app().get_panel());
        desk.global::<App>().set_welcome(self.app().get_welcome());
        self.fill(desk.global(), desk.global());
        *self.desk.borrow_mut() = Some(desk.clone());
        let _ = self.ask.send(Ask::Chats);
        self.apply();
        Some(desk)
    }

    /// Starts a new copy, which closes this one once it is ready to be seen.
    fn restart(&self) {
        if self.app().get_loading() {
            return;
        }
        self.stop_recording();
        self.save_film();
        self.save_now();
        let desk = self.desk().filter(|d| !overlay::handle(d.window()).is_some_and(overlay::minimized));
        let view = self.app().get_view();
        let place = Place {
            desk: desk.map(|d| {
                let (spot, size) = (d.window().position(), d.window().size());
                (d.global::<App>().get_panel().into(), [spot.x, spot.y, size.width as i32, size.height as i32], d.window().is_maximized())
            }),
            page: Some(view.to_string()).filter(|v| is_page(v)),
        };
        self.loading(true);
        if std::env::current_exe().and_then(|e| std::process::Command::new(e).args(["--restart", &place.to_words()]).spawn()).is_err() {
            return self.loading(false);
        }
        // Still here after this long means that the new copy never got going.
        Timer::single_shot(Duration::from_secs(8), || if let Some(n) = nova() { n.loading(false) });
    }

    fn loading(&self, on: bool) {
        self.each(|a| a.set_loading(on));
    }

    /// Opens what the old copy had open, in the same place, and then lets the old copy go.
    fn take_over(self: &Rc<Self>, place: Place) {
        self.loading(true);
        if let Some(page) = place.page {
            self.open_page(&page);
        }
        if let Some((panel, [x, y, w, h], big)) = place.desk {
            self.show_panel(&panel);
            if let Some(desk) = self.desk() {
                let window = desk.window();
                window.set_position(slint::PhysicalPosition::new(x, y));
                if big { window.set_maximized(true) } else { window.set_size(slint::PhysicalSize::new(w.max(1) as u32, h.max(1) as u32)) }
            }
        }
        // By now this copy's windows have been drawn over the old ones.
        Timer::single_shot(Duration::from_millis(60), || {
            std::thread::spawn(|| {
                system::close_running();
                on_ui(|n| {
                    if !alone() {
                        let _ = slint::quit_event_loop();
                        return;
                    }
                    n.set_keys();
                    n.loading(false);
                });
            });
        });
    }

    fn close_desk(&self) {
        self.stop_recording();
        if self.s.borrow().data.tray {
            let Some(desk) = self.desk() else { return };
            // The next one opens on the same panel and as big as this one was.
            self.app().set_panel(desk.global::<App>().get_panel());
            if !desk.window().is_maximized() && !overlay::handle(desk.window()).is_some_and(overlay::minimized) {
                self.desk_size.set(Some(desk.window().size()));
            }
            let _ = desk.hide();
            // Not right now, because one of its own buttons may be what closed it.
            Timer::single_shot(Duration::ZERO, move || {
                if let Some(n) = nova() { n.desk.borrow_mut().take_if(|d| Rc::ptr_eq(d, &desk)); }
            });
        } else {
            let _ = slint::quit_event_loop();
        }
    }

    /// Looks for a new version, or installs the one that was found.
    fn check_updates(&self, quietly: bool) {
        let (found, beta) = {
            let s = &mut *self.s.borrow_mut();
            if std::mem::replace(&mut s.busy, true) {
                return;
            }
            (if quietly { None } else { s.update.clone() }, s.data.beta)
        };
        if !quietly {
            self.app().set_update_text(if found.is_some() { "Downloading the update" } else { "Checking for updates" }.into());
            self.tell_desk();
        }
        std::thread::spawn(move || {
            unsafe {
                let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
            }
            if let Some(update) = found {
                let done = update::install_update(&update, |part| on_ui(move |n| {
                    n.app().set_update_text(format!("Downloading the update, {:.0}%", part * 100.0).into());
                    n.tell_desk();
                }));
                return on_ui(move |n| {
                    n.s.borrow_mut().busy = false;
                    match done {
                        Ok(()) => {
                            let _ = slint::quit_event_loop();
                        }
                        Err(why) => {
                            n.app().set_update_text(why.into());
                            n.tell_desk();
                        }
                    }
                });
            }
            let answer = update::check(VERSION, beta);
            on_ui(move |n| {
                n.s.borrow_mut().busy = false;
                let app = n.app();
                match answer {
                    Ok(Some(update)) => {
                        app.set_update_text(format!("Nova Desk {} is ready", update.version).into());
                        app.set_new_version(update.version.as_str().into());
                        app.set_notes(plain(&update.notes).into());
                        app.set_update_ready(true);
                        n.s.borrow_mut().update = Some(update);
                    }
                    Ok(None) => app.set_update_text("Nova Desk is up to date".into()),
                    Err(why) if !quietly => app.set_update_text(why.into()),
                    Err(_) => {}
                }
                n.tell_desk();
            });
        });
    }

    fn move_settings(&self, saving: bool) {
        let data = self.s.borrow().data.clone();
        std::thread::spawn(move || {
            let Some(path) = shell::ask_file(saving) else { return };
            let read = || serde_json::from_str::<Data>(&fs::read_to_string(&path).ok()?).ok();
            let (note, new) = if saving {
                (if settings::save(&path, &data).is_ok() { "Saved" } else { "Couldn't save there" }, None)
            } else {
                match read() { Some(new) => ("Settings loaded", Some(new.tidy())), None => ("That isn't a Nova Desk settings file", None) }
            };
            on_ui(move |n| {
                n.app().set_file_note(note.into());
                n.tell_desk();
                if let Some(new) = new {
                    // The display and startup entry belong to this PC, not to the file.
                    let (display, boot) = { let s = n.s.borrow(); (s.data.display.clone(), s.data.boot) };
                    n.s.borrow_mut().data = Data { display, boot, welcomed: true, ..new };
                    n.changed();
                    n.apply();
                    n.set_keys();
                }
            });
        });
    }

    fn preview(&self, kind: &str) {
        let app = self.app();
        if let Some(seen) = Seen::sample(kind) {
            self.go("rest");
            return self.show_pill(&seen);
        }
        match kind {
            "call" | "ring" => {
                app.set_caller("Maya".into());
                app.set_caller_initial("M".into());
                self.go("ring");
            }
            "message" | "note" => return self.try_notice(),
            _ => {
                app.set_reminder("Call Mum".into());
                app.set_reminder_at("8:00 PM".into());
                self.go("due");
            }
        }
        self.s.borrow_mut().sample = true;
    }

    // ---- Buttons ----

    fn connect(self: &Rc<Self>, app: &App<'_>) {
        /// Connects a callback in this window to a closure that gets the app first.
        macro_rules! on {
            ($($set:ident => |$n:ident $(, $arg:ident)*| $body:expr;)*) => {$(
                let weak = Rc::downgrade(self);
                app.$set(move |$($arg),*| { let Some($n) = weak.upgrade() else { return Default::default() }; $body });
            )*};
        }
        let order = |n: &Nova, o| { let _ = n.ask.send(Ask::Music(o)); };
        on! {
            on_tap => |n| if n.s.borrow().data.sounds { system::tick(); };
            on_finish_next => |n, i| {
                let at = n.s.borrow().tasks.iter().enumerate().filter(|(_, t)| !t.done).nth(i as usize).map(|(at, _)| at);
                if let Some(at) = at {
                    n.s.borrow_mut().tasks[at].done = true;
                    n.changed();
                    n.show_tasks();
                }
            };
            on_open_view => |n, page| { n.open_card(""); if page.is_empty() { n.open() } else { n.go(&page) } };
            on_switch_spotify => |n| {
                let on = n.app().get_spotify_ready() || n.app().get_spotify_waiting();
                let _ = n.spotify.send(if on { spotify::Ask::Forget } else { spotify::Ask::Connect });
            };
            on_like_song => |n| {
                let on = !n.app().get_liked();
                n.each(|a| a.set_liked(on));
                let _ = n.spotify.send(spotify::Ask::Like(n.track.borrow().clone(), on));
            };
            on_play_on => |n, id| { let _ = n.spotify.send(spotify::Ask::PlayOn(id.into())); };
            on_connect_calls => |n| n.discord.ask(discord::Ask::Connect);
            on_toggle_mute => |n| n.discord.ask(discord::Ask::Mute);
            on_toggle_deafen => |n| n.discord.ask(discord::Ask::Deafen);
            on_toggle_share => |n| if n.app().get_sharing() { n.discord.ask(discord::Ask::Share(None)) } else {
                n.app().set_running(list(Vec::new()));
                let _ = n.ask.send(Ask::Running);
                n.go("share");
            };
            on_share_app => |n, id| {
                n.discord.ask(discord::Ask::Share(id.parse().ok()));
                n.go("discord");
            };
            on_leave_call => |n| n.discord.ask(discord::Ask::Leave);
            on_join_call => |n| n.discord.ask(discord::Ask::Rejoin);
            on_answer_call => |n| n.go("rest");
            on_decline_call => |n| n.go("rest");
            on_play_pause => |n| { let on = !n.app().get_playing(); n.each(|a| a.set_playing(on)); order(&n, Order::PlayPause) };
            on_next_song => |n| order(&n, Order::Next);
            on_quick => |n, what| match what.as_str() {
                "mic" => { let _ = n.ask.send(Ask::Mic); }
                "theme" => {
                    { let data = &mut n.s.borrow_mut().data; data.theme = (data.theme + 1) % (THEMES + 1); }
                    n.changed();
                    n.apply();
                }
                what => {
                    // The notch gets out of the way first, or it would be in the screenshot.
                    n.go("rest");
                    let what = what.to_string();
                    Timer::single_shot(Duration::from_millis(350), move || match what.as_str() {
                        "shot" => { shell::open("ms-screenclip:", ""); }
                        "desktop" => desktop::show_desktop(),
                        _ => desktop::lock(),
                    });
                }
            };
            on_rec_pick => |n, kind| n.aim(kind);
            on_rec_pause => |n| n.pause_film();
            on_rec_end => |n, keep| n.end_film(keep);
            on_rec_switch => |n, which| n.switch_film(&which);
            on_pick_helper => |n, which| {
                n.s.borrow_mut().data.helper = which;
                n.notch.global::<Settings>().set_helper(which);
                if let Some(desk) = n.desk() { desk.global::<Settings>().set_helper(which); }
                n.changed();
            };
            on_toggle_lyrics => |n| {
                let on = { let data = &mut n.s.borrow_mut().data; data.lyrics = !data.lyrics; data.lyrics };
                n.notch.global::<Settings>().set_lyrics(on);
                if let Some(desk) = n.desk() { desk.global::<Settings>().set_lyrics(on); }
                n.changed();
                let _ = n.ask.send(Ask::Follow(on));
            };
            on_previous_song => |n| order(&n, Order::Previous);
            on_toggle_shuffle => |n| order(&n, Order::Shuffle);
            on_toggle_repeat => |n| order(&n, Order::Repeat);
            on_seek => |n, part| { n.each(|a| a.set_song_part(part)); order(&n, Order::Seek(part)) };
            on_set_volume => |n, i, value| {
                let mix = n.app().get_mix();
                if let Some(mut row) = mix.row_data(i as usize) {
                    row.value = value;
                    let _ = n.ask.send(Ask::Volume(row.name.to_string(), value));
                    mix.set_row_data(i as usize, row);
                }
            };
            on_toggle_timer => |n| { n.s.borrow_mut().focus.toggle(Instant::now()); n.show_timer() };
            on_reset_timer => |n| { n.s.borrow_mut().focus.reset(); n.show_timer() };
            on_set_timer => |n, minutes| {
                {
                    let s = &mut *n.s.borrow_mut();
                    s.data.focus = minutes.clamp(1, 99) as u32;
                    s.focus = Focus::new(s.data.focus);
                }
                n.changed();
                n.show_timer();
            };
            on_task_words => |n, i| n.s.borrow().tasks.get(i as usize).map(|t| t.words(Local::now().naive_local())).unwrap_or_default().into();
            on_change_task => |n, i, text| {
                let now = Local::now().naive_local();
                if let Some(t) = n.s.borrow_mut().tasks.get_mut(i as usize) && let Some(new) = t.rewritten(&text, now) { *t = new; }
                n.changed();
                n.show_tasks();
            };
            on_remove_task => |n, i| {
                {
                    let s = &mut *n.s.borrow_mut();
                    if (i as usize) < s.tasks.len() { s.tasks.remove(i as usize); }
                    s.reminding = s.reminding.filter(|r| *r != i as usize).map(|r| if r > i as usize { r - 1 } else { r });
                }
                n.changed();
                n.show_tasks();
            };
            on_toggle_task => |n, i| {
                if let Some(t) = n.s.borrow_mut().tasks.get_mut(i as usize) { t.done = !t.done; }
                n.changed();
                let rows = n.app().get_tasks();
                if let Some(mut row) = rows.row_data(i as usize) { row.done = !row.done; rows.set_row_data(i as usize, row); }
            };
            on_add_task => |n, text| {
                if let Some(item) = Item::read(&text, Local::now().naive_local()) {
                    n.s.borrow_mut().tasks.insert(0, item);
                    // Anything that pointed at a row now points one further down.
                    if let Some(i) = &mut n.s.borrow_mut().reminding { *i += 1; }
                    n.changed();
                    n.show_tasks();
                }
            };
            on_snooze => |n| n.end_reminder(true);
            on_finish_reminder => |n| n.end_reminder(false);
            on_copy_clip => |n, i| {
                let text = n.s.borrow().clips.get(i as usize).cloned();
                if let Some((text, _)) = text && listener::copy(&text) {
                    n.s.borrow_mut().copied = Some(text);
                    let rows = n.app().get_clips();
                    for (at, row) in rows.iter().enumerate() { rows.set_row_data(at, ClipItem { copied: at == i as usize, ..row }); }
                }
            };
            on_pause_clips => |n| { { let s = &mut *n.s.borrow_mut(); s.clips_paused = !s.clips_paused; } n.show_clips() };
            on_open_file => |n, i| {
                // Opening a file can let Windows run other messages first, so nothing may still be borrowed.
                if let Some(path) = n.file(i) { shell::open(&path, ""); }
            };
            on_copy_file => |n, i| if let Some(path) = n.file(i) { shell::copy_files(&[path]); };
            on_remove_file => |n, i| {
                if (i as usize) < n.s.borrow().files.len() { n.s.borrow_mut().files.remove(i as usize); }
                n.changed();
                n.show_files();
            };
            on_drag_file => |n, i| if let (Some(path), Some(hwnd)) = (n.file(i), overlay::handle(n.notch.window())) {
                // The notch's window is larger than it looks, and would catch the file when it is dropped underneath.
                overlay::style(hwnd, true, false);
                shell::drag_file(&path);
                overlay::let_go(hwnd);
            };
            on_favorite_app => |n, id| n.pin(&id);
            on_find_app => |n, typed| { n.app().set_searching(!typed.trim().is_empty()); let _ = n.ask.send(Ask::FindApp(typed.into())); };
            on_open_app => |n, id| { let _ = n.ask.send(Ask::OpenApp(id.into())); n.go("rest") };
            on_play_game => |n, i| {
                let rows = n.app().get_games();
                if let Some(mut row) = rows.row_data(i as usize) {
                    let _ = n.ask.send(Ask::Play(row.id));
                    row.starting = true;
                    rows.set_row_data(i as usize, row);
                }
            };
            on_filter_games => |n, filter| { n.s.borrow_mut().data.game_filter = filter; n.changed(); n.show_games() };
            on_hide_game => |n, i| if let Some(row) = n.app().get_games().row_data(i as usize) {
                n.s.borrow_mut().data.games_hidden.insert(row.id as u32, !row.hidden);
                n.changed();
                n.show_games()
            };
            on_start_game => |n, id| {
                let _ = n.ask.send(Ask::Play(id));
                let rows = n.app().get_recent_games();
                if let Some((i, row)) = rows.iter().enumerate().find(|(_, g)| g.id == id) { rows.set_row_data(i, Game { starting: true, ..row }); }
            };
            on_grab_box => |n, _id| { let board = n.s.borrow().data.board.clone(); n.s.borrow_mut().carried = Some(board) };
            on_move_box => |n, id, x, y| n.carry_box(&id, |b| crate::board::moved(b, &id, x, y), true);
            on_size_box => |n, id, w, h| n.carry_box(&id, |b| crate::board::sized(b, &id, w, h), false);
            on_drop_box => |n| if n.s.borrow_mut().carried.take().is_some() { n.changed(); n.show_board() };
            on_switch_box => |n, id| { { let board = &mut n.s.borrow_mut().data.board; *board = crate::board::flipped(board, &id); } n.changed(); n.show_board() };
            on_reset_board => |n| { n.s.borrow_mut().data.board = crate::board::usual(); n.changed(); n.show_board() };
            on_edit_board => |n| { n.go("rest"); n.show_panel("board"); };
            on_find_place => |n, typed| n.find_places(&typed);
            on_add_place => |n, i| n.add_place(i);
            on_remove_place => |n, i| {
                { let zones = &mut n.s.borrow_mut().data.zones; if (i as usize) < zones.len() { zones.remove(i as usize); } }
                n.changed();
                n.show_places();
            };
            // The box only takes text once the Nova Desk plugin in Jarvis has made itself known, and there is none yet.
            on_ask => |n, text| if !text.trim().is_empty() { n.app().set_asked(text) };
            on_settings_changed => |n| n.settings_changed();
            on_size_changed => |n, big| if big { n.open() } else { n.go("rest") };
            on_preview => |n, kind| n.preview(&kind);
            on_grab_notch => |n| n.grab();
            on_drop_notch => |n| if let Some(drag) = &mut n.s.borrow_mut().drag { drag.held = false };
            on_convert_to => |n, to| n.convert(to.into());
            on_open_notice => |n| n.end_notice(true);
            on_close_notice => |n| n.end_notice(false);
            on_ask_helper => |n, which, text| n.ask_helper(which, &text);
            on_switch_chat => |n, word| n.switch_chat(&word);
            on_switch_notice_app => |n, id| n.switch_notifier(&id);
            on_allow_notices => |n| { let _ = n; shell::open("ms-settings:privacy-notifications", ""); };
            on_switch_pill => |n, id| {
                {
                    let off = &mut n.s.borrow_mut().data.pills_off;
                    if !off.remove(id.as_str()) { off.insert(id.into()); }
                }
                n.changed();
                n.show_pills();
            };
            on_record_bind => |n, id| n.record(&id);
            on_bind_key => |n, text, ctrl, alt, shift| n.bind_key(&text, ctrl, alt, shift);
            on_bind_release => |n| n.bind_release();
            on_switch_bind => |n, id| {
                {
                    let off = &mut n.s.borrow_mut().data.binds_off;
                    if !off.remove(id.as_str()) { off.insert(id.into()); }
                }
                n.changed();
                n.show_binds();
                n.set_keys();
            };
            on_see_looks => |n| n.see_looks(None);
            on_pick_look => |n, i| {
                {
                    let look = &mut n.s.borrow_mut().look;
                    look.pick = usize::try_from(i - 1).ok();
                    if look.pick.is_none() {
                        look.on = look.own;
                    } else if !look.on[..4].contains(&true) {
                        // A look with none of the styled parts on would change nothing.
                        look.on[..5].fill(true);
                    }
                    if look.pick.is_some() {
                        looks::fit(&mut look.on, desktop::light());
                    }
                }
                n.show_looks();
            };
            on_flip_look => |n, i| {
                {
                    let on = &mut n.s.borrow_mut().look.on;
                    on[i as usize] = !on[i as usize];
                    looks::fit(on, desktop::light());
                }
                n.show_looks();
            };
            on_apply_look => |n| {
                let job = { let s = n.s.borrow(); Job { look: s.look.pick, on: s.look.on } };
                n.change_looks(job);
            };
            on_cancel_bind => |n| n.stop_recording();
            on_reset_bind => |n, id| if let Some(i) = keys::ALL.iter().position(|k| k.0 == id.as_str()) { n.reset_bind(i) };
            on_pick_theme => |n, i| { n.s.borrow_mut().data.theme = i; n.changed(); n.apply() };
            on_check_updates => |n| n.check_updates(false);
            on_open_site => |n, page| { let _ = n; shell::open(&page, ""); };
            on_export_settings => |n| n.move_settings(true);
            on_import_settings => |n| n.move_settings(false);
            on_open_settings => |n| { n.go("rest"); n.open_desk(); };
            on_close_window => |n| n.close_desk();
            // Asked of Windows each time. Slint's own `minimized` stays true after a restore, and then setting it does nothing.
            on_minimize_window => |n| if let Some(d) = n.desk() { d.window().with_winit_window(|w| w.set_minimized(true)); };
            on_drag_window => |n| if let Some(hwnd) = n.desk().and_then(|d| overlay::handle(d.window())) { overlay::drag(hwnd); };
            on_wants_keyboard => |n| n.start_typing();
            on_open_card => |n, id| n.open_card(&id);
            on_grab_widget => |n, id| n.grab_widget(&id);
            on_switch_widget => |n, id| n.switch_widget(&id);
            on_reset_widgets => |n| { n.s.borrow_mut().data.widgets_at.clear(); n.changed(); n.lay_strip(); };
            on_open_drive => |n, name| { n.open_card(""); shell::open(format!("{name}\\"), ""); };
            on_open_task_manager => |n| { n.open_card(""); shell::open("taskmgr.exe", ""); };
            on_widget_settings => |n| n.show_panel("widgets");
        }
    }

    fn connect_windows(self: &Rc<Self>) {
        // Closing the notch from outside, such as with Alt+F4, must not end it.
        self.notch.window().on_close_requested(|| CloseRequestResponse::KeepWindowShown);
        let weak = Rc::downgrade(self);
        self.notch.window().on_winit_window_event(move |_, event| {
            let Some(n) = weak.upgrade() else { return EventResult::Propagate };
            match event {
                WindowEvent::RedrawRequested => n.draw_glass(glass::NOTCH),
                WindowEvent::HoveredFile(path) => n.file_over(path),
                WindowEvent::HoveredFileCancelled => n.files_gone(),
                WindowEvent::DroppedFile(path) => n.file_dropped(path),
                _ => {}
            }
            n.pan_button(false, event)
        });
        self._tray.on_open(|| if let Some(n) = nova() { n.open_desk() });
        self._tray.on_restart(|| if let Some(n) = nova() { n.restart() });
        self._tray.on_quit(|| { let _ = slint::quit_event_loop(); });
    }
}

#[cfg(test)]
mod tests {
    use super::Place;

    #[test]
    fn a_restart_remembers_what_was_open() {
        for place in [
            Place::default(),
            Place { desk: Some(("theme".into(), [-1900, 40, 800, 600], false)), page: None },
            Place { desk: Some(("keys".into(), [0, 0, 1920, 1040], true)), page: Some("steam".into()) },
        ] {
            assert_eq!(Place::from_words(&place.to_words()), place);
        }
        assert_eq!(Place::from_words("oops"), Place::default());
    }
}
