//! The installer's window. It shows what is on this PC and what is newest, and each step as it happens.
use crate::{SetupWindow, Step, Theme, VERSION, settings, update::{self, Offer, Update}, win::overlay};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, VecModel, winit_030::winit::platform::windows::{CornerPreference, WindowAttributesExtWindows}};
use std::{sync::{Arc, Mutex}, time::Duration};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};

/// The newer version on GitHub, if there is one.
type Found = Arc<Mutex<Option<Update>>>;

/// `at_once`: an update that was already agreed to, so it starts by itself and closes when it is done.
pub fn run(at_once: bool) -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new().with_winit_window_attributes_hook(|a| a.with_corner_preference(CornerPreference::Round)).select()?;
    let ui = SetupWindow::new()?;
    let data = settings::load::<settings::Data>(&settings::folder().join("settings.json")).tidy();
    ui.global::<Theme>().invoke_pick(data.theme);
    ui.global::<Theme>().set_blend(1.0);
    ui.set_folder(update::home().map(|h| h.display().to_string()).unwrap_or_default().into());
    let found = Found::default();

    let weak = ui.as_weak();
    ui.on_close_window(|| { let _ = slint::quit_event_loop(); });
    ui.on_drag({ let weak = weak.clone(); move || if let Some(hwnd) = weak.upgrade().and_then(|ui| overlay::handle(ui.window())) { overlay::drag(hwnd); } });
    ui.on_check({ let (weak, found) = (weak.clone(), found.clone()); move || if let Some(ui) = weak.upgrade() { check(&ui, data.beta, found.clone()); } });
    ui.on_go({
        let (weak, found) = (weak.clone(), found.clone());
        move || {
            let Some(ui) = weak.upgrade() else { return };
            match ui.get_main().as_str() {
                "Open Nova Desk" => {
                    let _ = update::exe().map(|e| std::process::Command::new(e).spawn());
                    let _ = slint::quit_event_loop();
                }
                "Done" => { let _ = slint::quit_event_loop(); }
                _ => install(&ui, found.lock().unwrap().clone(), false),
            }
        }
    });
    ui.on_go_other({ let found = found.clone(); move || if let Some(ui) = weak.upgrade() { install(&ui, found.lock().unwrap().clone(), false); } });
    if at_once { install(&ui, None, true) } else { check(&ui, data.beta, found) }
    ui.run()
}

/// Works away from the window, with Windows' own web client ready for use.
fn aside(work: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        work();
    });
}

fn check(ui: &SetupWindow, beta: bool, found: Found) {
    ui.set_busy(true);
    ui.set_part(-1.0);
    ui.set_steps(ModelRc::default());
    ui.set_heading("Checking for updates".into());
    ui.set_detail("Asking GitHub for the newest version".into());
    let (there, moving) = (update::installed(), update::cloud_copy().is_some());
    ui.set_installed(there.as_deref().unwrap_or("Not installed").into());
    ui.set_newest("Checking".into());
    let weak = ui.as_weak();
    aside(move || {
        let answer = update::check(VERSION, beta);
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let offline = answer.is_err();
            let newer = answer.ok().flatten();
            let version = newer.as_ref().map_or(VERSION.to_string(), |u| u.version.clone());
            ui.set_newest(if offline { format!("{version}, in this installer") } else { version.clone() }.into());
            let (heading, detail, main, other) = match update::offer(there.as_deref(), &version) {
                Offer::Install => ("Ready to install".to_string(), "It goes in your Documents folder. You can change everything later.".to_string(), "Install", String::new()),
                Offer::Update | Offer::Same if moving => (format!("Update to {version}"), "It moves out of OneDrive into the Documents folder on this PC. Your settings stay as they are.".into(), "Update", String::new()),
                Offer::Update => (format!("Update to {version}"), "Your settings, to-dos and files stay as they are.".into(), "Update", String::new()),
                Offer::Same => ("Nova Desk is up to date".into(), "There is nothing to install.".into(), "Open Nova Desk", "Install again".into()),
                Offer::Older => ("You have a newer version".into(), "This installer has an older one, so there is nothing to do.".into(), "Open Nova Desk", format!("Go back to {version}")),
            };
            ui.set_heading(heading.into());
            ui.set_detail(if offline && !moving { "Couldn't reach GitHub, so this installer's own version is used.".into() } else { SharedString::from(detail) });
            ui.set_main(main.into());
            ui.set_other(other.into());
            *found.lock().unwrap() = newer;
            ui.set_busy(false);
        });
    });
}

fn show(ui: &SetupWindow, steps: &[&str], now: usize, state: i32) {
    ui.set_steps(ModelRc::new(VecModel::from(steps.iter().enumerate().map(|(i, s)| Step {
        name: (*s).into(),
        state: if i < now { 2 } else if i == now { state } else { 0 },
    }).collect::<Vec<_>>())));
}

fn install(ui: &SetupWindow, newer: Option<Update>, at_once: bool) {
    ui.set_busy(true);
    ui.set_heading(if at_once || update::installed().is_some() { "Updating Nova Desk" } else { "Installing Nova Desk" }.into());
    ui.set_detail("Please leave this window open.".into());
    let steps: Vec<&str> = newer.iter().map(|_| "Download").chain(update::STEPS).collect();
    show(ui, &steps, 0, 1);
    let weak = ui.as_weak();
    aside(move || {
        let at = Arc::new(Mutex::new(0));
        let downloaded = newer.is_some();
        let done = match newer {
            // The version that was downloaded has an installer window of its own and carries on from here.
            Some(update) => {
                let weak = weak.clone();
                update::install_update(&update, move |part| { let _ = weak.upgrade_in_event_loop(move |ui| ui.set_part(part)); })
            }
            None => update::install(|step| {
                *at.lock().unwrap() = step;
                let _ = weak.upgrade_in_event_loop(move |ui| show(&ui, &update::STEPS, step, 1));
                // Long enough to read. The steps themselves take almost no time.
                std::thread::sleep(Duration::from_millis(350));
            }),
        };
        let at = *at.lock().unwrap();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.set_part(-1.0);
            match done {
                Ok(()) if downloaded => { let _ = slint::quit_event_loop(); }
                Ok(()) => {
                    show(&ui, &steps, steps.len(), 2);
                    ui.set_heading(format!("Nova Desk {VERSION} is installed").into());
                    ui.set_detail("It's at the top of your screen, and in the tray.".into());
                    ui.set_main("Done".into());
                    ui.set_other("".into());
                    ui.set_busy(false);
                    if at_once {
                        Timer::single_shot(Duration::from_secs(3), || { let _ = slint::quit_event_loop(); });
                    }
                }
                Err(why) => {
                    show(&ui, &steps, at, 3);
                    ui.set_heading("That didn't work".into());
                    ui.set_detail(why.into());
                    ui.set_main("Try again".into());
                    ui.set_other("".into());
                    ui.set_busy(false);
                }
            }
        });
    });
}
