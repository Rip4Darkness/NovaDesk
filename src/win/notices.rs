//! Reads Windows notifications as they pop up and keeps Windows' own pop-up off the screen for the ones the notch shows.
//! Tried on a real PC: Windows never announces a new notification to an app like this one, but its pop-up is a window,
//! and windows announce themselves. Only that window is moved, and it goes back to its place by itself the next time, so
//! nothing stays changed if Nova Desk stops. Windows still plays the sound and decides by itself when to be quiet.
use super::{Pixels, shell::{self, Found}, text, toasts};
use crate::chats;
use std::{cell::RefCell, collections::{BTreeSet, HashMap, HashSet}, sync::mpsc::{Receiver, Sender, channel}, time::{Duration, Instant}};
use windows::{
    Foundation::Size,
    Storage::Streams::DataReader,
    UI::Notifications::{KnownNotificationBindings, Management::{UserNotificationListener, UserNotificationListenerAccessStatus}, NotificationKinds, UserNotification},
    Win32::{
        Foundation::*,
        System::{Registry::*, Threading::GetCurrentThreadId, WinRT::{RO_INIT_MULTITHREADED, RoInitialize}},
        UI::{Accessibility::*, HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
    },
    core::*,
};

#[derive(Clone, Default)]
pub struct Notice {
    pub id: u32,
    pub app_id: String,
    pub app: String,
    pub title: String,
    pub text: String,
    pub icon: Option<Pixels>,
    /// The conversation, for a message that Discord sent itself. Its icon is the picture of who wrote it.
    pub chat: String,
    /// The picture of who sent it, from the chat apps that were asked for.
    pub face: Option<Pixels>,
}

pub enum Heard {
    Came(Notice),
    /// Windows doesn't let this app read notifications.
    Blocked(bool),
    /// Apps that sent some before, the latest first.
    Apps(Vec<Found>),
}

enum Told {
    Want(i32, BTreeSet<String>),
    Clear(u32),
}

pub struct Notices {
    tell: Sender<Told>,
    thread: u32,
}

impl Notices {
    pub fn listen(heard: impl Fn(Heard) + Copy + Send + 'static) -> Notices {
        let (tell, told) = channel();
        let (ready, thread) = channel();
        std::thread::spawn(move || {
            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
                // Makes the queue that the messages below go to.
                let _ = PeekMessageW(&mut MSG::default(), None, WM_APP, WM_APP, PM_NOREMOVE);
                let _ = ready.send(GetCurrentThreadId());
            }
            run(told, heard);
        });
        Notices { tell, thread: thread.recv().unwrap_or_default() }
    }

    /// 0: none, 1: every app's, 2: only from these apps. Of the ones asked for by a word of their id, also the sender's picture.
    pub fn want(&self, which: i32, apps: &BTreeSet<String>) {
        self.send(Told::Want(which, apps.clone()));
    }

    /// Takes one out of Windows' list.
    pub fn clear(&self, id: u32) {
        self.send(Told::Clear(id));
    }

    fn send(&self, told: Told) {
        let _ = self.tell.send(told);
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_APP, WPARAM(0), LPARAM(0));
        }
    }
}

/// Windows' pop-up, for as long as it can be seen.
#[derive(Default)]
struct Popup {
    window: HWND,
    /// Where Windows had put it, to bring it back.
    left: i32,
    since: Option<Instant>,
    away: bool,
    /// The process whose windows are followed while they move.
    owner: u32,
    hook: HWINEVENTHOOK,
}

thread_local! {
    static POPUP: RefCell<Popup> = RefCell::default();
}

/// So far off every display that nobody has one there.
const AWAY: i32 = -30_000;

/// The pop-up is the only window of its kind with this width. Its title would do too, but that is in Windows' language.
fn is_popup(window: HWND) -> bool {
    let mut class = [0u16; 64];
    unsafe {
        GetClassNameW(window, &mut class);
        let mut at = RECT::default();
        let wide = GetWindowRect(window, &mut at).map_or(0, |_| at.right - at.left) as f32 * 96.0 / GetDpiForWindow(window).max(96) as f32;
        let mut process = 0;
        GetWindowThreadProcessId(window, Some(&mut process));
        text(&class) == "Windows.UI.Core.CoreWindow" && (wide - 396.0).abs() < 3.0
            && shell::app_path(process).is_some_and(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("ShellExperienceHost.exe")))
    }
}

fn place(window: HWND, left: i32) {
    unsafe {
        let mut at = RECT::default();
        if GetWindowRect(window, &mut at).is_ok() && at.left != left {
            let _ = SetWindowPos(window, None, left, at.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
}

unsafe extern "system" fn noticed(_: HWINEVENTHOOK, event: u32, window: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW.0 || window.is_invalid() {
        return;
    }
    POPUP.with_borrow_mut(|p| unsafe {
        match event {
            EVENT_OBJECT_UNCLOAKED if is_popup(window) => {
                let mut at = RECT::default();
                let _ = GetWindowRect(window, &mut at);
                if at.left > AWAY {
                    p.left = at.left;
                }
                // Away until it is known whose it is, which takes a moment. Windows slides it in after that.
                (p.window, p.since, p.away) = (window, Some(Instant::now()), true);
                place(window, AWAY);
                let mut process = 0;
                GetWindowThreadProcessId(window, Some(&mut process));
                if process != p.owner {
                    let _ = UnhookWinEvent(p.hook);
                    p.owner = process;
                    p.hook = SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(noticed), process, 0, WINEVENT_OUTOFCONTEXT);
                }
                let _ = PostThreadMessageW(GetCurrentThreadId(), WM_APP, WPARAM(0), LPARAM(0));
            }
            EVENT_OBJECT_CLOAKED if window == p.window => p.since = None,
            // Windows puts it back in its place whenever its size changes.
            EVENT_OBJECT_LOCATIONCHANGE if window == p.window && p.since.is_some() => {
                let mut at = RECT::default();
                if GetWindowRect(window, &mut at).is_ok() && at.left != AWAY {
                    p.left = at.left;
                    if p.away {
                        place(window, AWAY);
                    }
                }
            }
            _ => {}
        }
    });
}

fn run(told: Receiver<Told>, heard: impl Fn(Heard) + Copy + Send + 'static) {
    let Ok(list) = UserNotificationListener::Current() else { return };
    let (mut which, mut picked) = (0, BTreeSet::new());
    let mut known = HashSet::new();
    let mut hook = HWINEVENTHOOK::default();
    let (mut timer, mut decided) = (0, None);
    let mut open = true;
    let mut message = MSG::default();
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            while let Ok(told) = told.try_recv() {
                match told {
                    Told::Clear(id) => { let _ = list.RemoveNotification(id); }
                    Told::Want(now, apps) if (now, &apps) != (which, &picked) => {
                        let (was, fresh) = (which, which == 0 && now != 0);
                        (which, picked) = (now, apps);
                        if fresh {
                            open = allowed(&list);
                            heard(Heard::Blocked(!open));
                            // What is there already has been seen.
                            known = read(&list).iter().filter_map(|n| n.Id().ok()).collect();
                            if hook.is_invalid() {
                                hook = SetWinEventHook(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED, None, Some(noticed), 0, 0, WINEVENT_OUTOFCONTEXT);
                            }
                        }
                        if which == 0 && !hook.is_invalid() {
                            let _ = UnhookWinEvent(std::mem::take(&mut hook));
                            POPUP.with_borrow_mut(|p| {
                                let _ = UnhookWinEvent(p.hook);
                                if p.since.is_some() && p.away {
                                    place(p.window, p.left);
                                }
                                *p = Popup::default();
                            });
                        }
                        if which == 2 && was != 2 {
                            heard(Heard::Apps(senders(&list)));
                        }
                    }
                    _ => {}
                }
            }
            // The person may allow it in Windows' settings any moment.
            if which != 0 && !open {
                open = allowed(&list);
                if open {
                    known = read(&list).iter().filter_map(|n| n.Id().ok()).collect();
                    heard(Heard::Blocked(false));
                } else {
                    timer = SetTimer(None, timer, 3000, None);
                }
            } else if let Some(since) = POPUP.with_borrow(|p| p.since) {
                let found: Vec<_> = read(&list).into_iter().filter(|n| n.Id().is_ok_and(|id| known.insert(id))).collect();
                let (mut ours, mut came) = (None, Vec::new());
                for one in found {
                    let app = one.AppInfo().and_then(|a| a.AppUserModelId()).unwrap_or_default().to_string();
                    let chat = chats::wanted(&app, picked.iter()).is_some();
                    let mine = which == 1 || chat || picked.contains(&app);
                    ours = Some(mine);
                    // While Windows was told to be quiet, they only went to its list.
                    if mine && age(&one) < Duration::from_secs(15) {
                        came.push((one, app, chat));
                    }
                }
                if !came.is_empty() {
                    // Icons take a while, and this thread has to be quick when Windows puts its pop-up back.
                    std::thread::spawn(move || {
                        let _ = RoInitialize(RO_INIT_MULTITHREADED);
                        came.into_iter().for_each(|(one, app, chat)| {
                            let face = if chat { one.Id().ok().and_then(|id| toasts::face(id, &app)) } else { None };
                            heard(Heard::Came(Notice { face, ..notice(&one, app) }));
                        });
                    });
                }
                POPUP.with_borrow_mut(|p| {
                    // Still nothing after this long: a pop-up that isn't in the list, so it stays Windows' own.
                    let late = decided != Some(since) && since.elapsed() > Duration::from_millis(600);
                    if let Some(ours) = ours.or(late.then_some(false)) {
                        (p.away, decided) = (ours, Some(since));
                        place(p.window, if ours { AWAY } else { p.left });
                    }
                });
                // More can arrive while this one is up, without a word from Windows.
                timer = SetTimer(None, timer, if decided != Some(since) { 60 } else { 500 }, None);
            } else if timer != 0 {
                let _ = KillTimer(None, timer);
                timer = 0;
            }
            DispatchMessageW(&message);
        }
    }
}

fn allowed(list: &UserNotificationListener) -> bool {
    list.RequestAccessAsync().and_then(|a| a.join()).is_ok_and(|a| a == UserNotificationListenerAccessStatus::Allowed)
}

fn read(list: &UserNotificationListener) -> Vec<UserNotification> {
    list.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()).map(|all| all.into_iter().collect()).unwrap_or_default()
}

fn age(one: &UserNotification) -> Duration {
    // Windows counts in tenths of a microsecond since 1601.
    let now = std::time::UNIX_EPOCH.elapsed().unwrap_or_default() + Duration::from_secs(11_644_473_600);
    let made = Duration::from_micros(one.CreationTime().map_or(0, |t| t.UniversalTime) as u64 / 10);
    now.saturating_sub(made)
}

fn notice(one: &UserNotification, app_id: String) -> Notice {
    let words = || -> Result<Vec<String>> {
        let all = one.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?.GetTextElements()?;
        Ok(all.into_iter().filter_map(|t| t.Text().ok()).map(|t| t.to_string().split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty()).collect())
    };
    let mut words = words().unwrap_or_default().into_iter();
    let app = name(one);
    Notice { id: one.Id().unwrap_or_default(), title: words.next().unwrap_or_else(|| app.clone()), text: words.collect::<Vec<_>>().join(" "), icon: icon(&app_id).or_else(|| logo(one).ok()).or_else(|| family(&app_id)), app, app_id, chat: String::new(), face: None }
}

/// The app's own icon in colour: from the Start menu, or the one it gave Windows for its notifications.
fn icon(id: &str) -> Option<Pixels> {
    shell::app_icon(id).or_else(|| [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| {
        let (mut path, mut size) = ([0u16; 1024], 2048);
        let key = HSTRING::from(format!(r"Software\Classes\AppUserModelId\{id}"));
        unsafe { RegGetValueW(root, &key, w!("IconUri"), RRF_RT_REG_SZ, None, Some(path.as_mut_ptr() as _), Some(&mut size)) }.ok().ok()?;
        shell::icon_in(&text(&path))
    }))
}

/// The main app of the package that it is from, such as Phone Link for everything on a phone.
fn family(id: &str) -> Option<Pixels> {
    shell::app_icon(&format!("{}!App", id.split_once('!')?.0))
}

/// What Windows itself would draw beside it.
fn logo(one: &UserNotification) -> Result<Pixels> {
    let stream = one.AppInfo()?.DisplayInfo()?.GetLogo(Size { Width: 64.0, Height: 64.0 })?.OpenReadAsync()?.join()?;
    let size = stream.Size()? as u32;
    let reader = DataReader::CreateDataReader(&stream)?;
    reader.LoadAsync(size)?.join()?;
    let mut bytes = vec![0; size as usize];
    reader.ReadBytes(&mut bytes)?;
    shell::drawing(&bytes).ok_or_else(Error::empty)
}

fn name(one: &UserNotification) -> String {
    one.AppInfo().and_then(|a| a.DisplayInfo()).and_then(|d| d.DisplayName()).unwrap_or_default().to_string()
}

/// Every app that sent a notification before, by its name, the latest first.
fn senders(list: &UserNotificationListener) -> Vec<Found> {
    let mut names: HashMap<String, String> = shell::apps().unwrap_or_default().into_iter().map(|a| (a.id, a.name)).collect();
    names.extend(read(list).iter().filter_map(|n| Some((n.AppInfo().ok()?.AppUserModelId().ok()?.to_string(), name(n)))).filter(|n| !n.1.is_empty()));
    let mut out: Vec<(u64, Found)> = names.into_iter().filter_map(|(id, name)| Some((last_sent(&id)?, Found { icon: None, name, id }))).collect();
    out.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    out.truncate(40);
    out.into_iter().map(|(_, app)| Found { icon: icon(&app.id).or_else(|| family(&app.id)), ..app }).collect()
}

/// When Windows last got one from this app, if it ever did.
fn last_sent(id: &str) -> Option<u64> {
    let (mut at, mut size) = (0u64, 8);
    let key = HSTRING::from(format!(r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\{id}"));
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &key, w!("LastNotificationAddedTime"), RRF_RT_REG_QWORD, None, Some(&mut at as *mut _ as _), Some(&mut size)).is_ok().then_some(at) }
}
