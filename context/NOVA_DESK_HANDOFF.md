# Nova Desk cross-agent handoff

What gets lost between sessions: intent, decisions, checks and the next step.

## Session log

Add new entries directly below this template.

```markdown
### YYYY-MM-DD · Agent · Task

- Branch and status (complete, in progress, or blocked)
- Changes and key files
- Decisions and context needed to resume
- Checks and results, including checks still pending
- Next action or blocker
```

### 2027-01-02 · Claude (cloud) · Live volume bars, Spotify colours

- On `dev/v1.0.0`: the owner's three wishes of 14:40, in the archive. Linux 84 + 1 and Wine 100 tests pass.
- The owner made the source private too early and then public again: every installed version and the website's button look there. It stays public until a version that looks in `Rip4Darkness/NovaDesk-Downloads` (public, still empty) is out and people have it. Cloud sessions can't create releases, so a workflow has to fill that repository.
- The friend's beta (1.1.1.033) lacks everything from the message features on. It goes to `beta` when the owner says so, after they tried the build, and the live privacy page still lacks the ChatGPT/Claude and Spotify paragraphs.
- Written after that, in the archive: the Discord activity, the update address, and a log of field names to find out who is being rung. Linux 84 + 1 and Wine 101 tests pass.
- **Next:** the owner tries the build and makes the key for the downloads repository; then a test call for the ringing, and the real app's memory.

### 2027-01-02 · Claude (cloud) · v1.1.1, a crash at every start on some PCs

- The owner approved a release and a beta with only the crash and light mode fixes. v1.1.1 is v1.1.0 plus those. The beta is 5e14d2c plus those, so it has none of the message features that wait for the privacy page. Details in the archive.
- `dev/v1.0.0` has both, and everything from the entry below. Checked on the owner's PC, sample data: glass edges, hide and show, 125% and 200%, 60 pictures a second. At 200% the slowest picture took 12.8 ms on a fast PC, so look at a slow laptop.
- v1.1.1 is out, and the beta (1.1.1.033) was pushed right after it. The owner then asked for five more things, at the top of the roadmap. None is started: they build when the owner says so.
- **Next:** the laptop installs the new version from its setup file, because a version that can't open can't update itself. Then the dev build for the owner's PC and the real app's memory there.

### 2027-01-02 · Claude (cloud) · Nova Desk without the graphics card, fixes of 1.1.0.051

- The owner's PC runs 1.1.0.051 (45a516c): Spotify's lists as dropdowns, the notch staying out of screenshots, the call timer through restarts, picking Claude in the ask box. Spotify's sign-in, like, queue and devices work there.
- On `dev/v1.0.0`: every window is drawn by Slint's software renderer. **No split into two processes any more**, which the owner had approved only to save memory: this saves more and stays one process. Numbers in the archive.
- Tried before and dropped: a second process for everything large (its own 127 MB while open, 0.3 s to open), and DirectX 12 (44 MB open, but a full second to open once its memory is given back).
- `transform-rotation` does nothing any more. Use a `Path`, like the clock's `Hand`.
- **To check on the owner's PC before they get it:** memory at rest, open, with the taskbar widgets and after an hour; blur in both glass themes; the 125% display; emoji in colour; screen recording hiding the notch; a window hidden and shown again.
- **Before the push to `beta`:** the live privacy page has to cover messages and the chat apps' pictures. `call.json` holds a channel's number and two times, only on the PC and only during a call.
- **Next:** those checks, then a build for the owner.

### 2027-01-02 · Claude (cloud) · Chat apps, call timer, memory trial

- On `dev/v1.0.0`, not on `beta`: WhatsApp, Telegram, Slack and Teams messages, the dotted call timer, bigger pictures. 78 + 1 tests pass on Linux, and the Discord, strip and chats ones under Wine. Details in the archive. The owner confirmed that Discord's calls and messages work, after adding themselves as an App Tester.
- **Before the push to `beta`:** the live privacy page has to cover Discord messages, and the chat apps' pictures. The owner has the text for ChatGPT.
- **Memory trial, measured on the owner's PC** (AMD, own memory in use / reserved, after 70 s): a window drawn with OpenGL 127 / 333 MB, the same one drawn on the processor 4.9 / 5.7 MB, a small one 2.5 / 3.3 MB. Dropping the OpenGL window gives nothing back while the process lives, and its driver takes about 2.5 s of processor time to start.
- **Two app spots, the ask box, alerts from ChatGPT and Claude, and Spotify on the Music page** are written too, not yet in the build on the owner's PC. The owner made the application at Spotify. Its number is in `src/spotify.rs` and isn't a secret. First to try: the real sign-in, a like and a device change.
- More from the trial: a new process with OpenGL needs about 0.33 s to its first picture (1.3 s the first time after an update). The small notch drawn on the processor works with see-through edges through `UpdateLayeredWindow`, 3 MB and on screen in 0.1 s, but it needs its own Slint platform, so its own process. Not tried: animations at full speed, the mouse, scaling above 100%.

### 2027-01-02 · Claude (cloud) · Messages, sharing an app, blur, fullscreen

- On `dev/v1.0.0` (3cb4e38), not on `beta`. The owner's whole list is written and tests pass; it is being built and tried on the owner's PC. Details in the archive.
- **Build on the owner's PC, never make them wait for GitHub** (owner): a clone in `C:\Nova-Desk-source`, because windres breaks on the space in the user folder, then the rename swap into `Documents\Nova-Desk`. Collect wishes and build only when the owner says so. Push `beta` afterwards.
- **Before the push to `beta`:** the privacy policy has to say that messages can be read. The text is written and the owner gives it to ChatGPT for the site.
- To try with the real Discord: the messages switch, a message with its picture and no second pop-up, sharing an app, and sharing a screen.
- To hear from the friend with Minecraft: whether "Show over games" is on, the graphics card and the resolution.
- **Next, picked by the owner:** the memory trial in the roadmap.

### 2027-01-02 · Claude (cloud) · Screen share button and policy pages

- The build on GitHub only installs the 64-bit C compiler now, a quarter of what it fetched before (280 MB from a slow mirror held one up for 15 minutes). If the next beta misses a tool, that is why.
- **Next: real blur behind the taskbar cards, then behind the open notch** (owner). `overlay::blur` fills the whole window with square corners, and the windows are larger than what shows. To try: a window of its own behind the card that draws a `CreateHostBackdropBrush` (with `DWMWA_USE_HOSTBACKDROPBRUSH`) clipped to a rounded rectangle, which Windows smooths and can animate. `SetWindowRgn` would leave jagged corners. Needs trying on the owner's PC.
- On `dev/v1.0.0` and `beta`. Stacked faces in the small notch, and a screen share button. `%APPDATA%\NovaDesk\discord.log` has what Discord refused last.
- The owner confirmed that mute, deafen and leave work with the real Discord.
- The privacy policy and terms are written (contact support@nordstacklabs.com) and live at `apps.nordstacklabs.com/novadesk/privacy` and `/novadesk/terms`. Connections links to both, and the owner put them in Discord's portal. Next: the owner asks Discord's developer support for approval, with the screen sharing scopes in the message.
- The policy promises what the code does: clipboard only in memory, notifications never kept, the Discord key encrypted and deleted with the switch. A change to any of these, or a new place the app goes online, needs the policy changed first.

### 2027-01-02 · Claude (cloud) · Discord and motion

- On `dev/v1.0.0` and `beta`. The Discord connection is built and the owner connected to the real Discord with 1.1.0.025. Details in the archive.
- The owner made the application at Discord (Public Client on, redirect `http://127.0.0.1/callback`, which has to match exactly). Its number is in `src/discord.rs` and isn't a secret. A client secret must never be needed.
- Connecting worked for the application's owner; anyone else gets `invalid_scope` until they are on the App Testers list in Discord's portal, or Discord approves the application. To find out on the owner's PC: whether letters with marks stacked on them look right (plain decorated ones do, `src/fonts.rs`), and whether Nova Desk locks Discord's own mute button, as Discord's documents warn. `discord.log` has the last refusal.
- Also new: taskbar cards fade, dragged taskbar widgets show where they land, and the notch says when a widget has no room.
- Discord's developer terms require a privacy policy, linked in its portal and easy to reach in the app, before anyone but the owner connects. Next: draft it from what the app does, the owner reads it, then it goes on the site and a link beside Connect. Terms of service aren't required.

### 2027-01-01 · Claude (cloud) · Less memory

- On `dev/v1.0.0` and `beta`. Owner: 50 to 100 MB with everything open, 2 to 15 MB with only the notch.
- The app window and the taskbar card only exist while they are needed, and unused memory goes back to Windows once the small notch is alone. Details in the archive.
- To change something shown in the app window: set it on `self.app()` and call `tell_desk()`, or use `each()`. A new property in `App` goes in the list in `src/strip.rs`; a test checks it.
- `SLINT_DESTROY_WINDOW_ON_HIDE` is no shortcut: the recreated window loses its attributes (bare frame, rounded corners, smallest size).
- Also battery rings in the taskbar widget (no number) and the smallest dashboard box (number under it). The owner checks them, then **Discord is next** (owner, 23:38): it needs an application only the owner can create.
- Next: measure on the owner's PC. If it is still too much, look at the graphics memory of the notch's 1040x620 window and the taskbar strip.

### 2027-01-01 · Claude (cloud) · Device pop-ups at once, icons in the middle

- On `dev/v1.0.0` and `beta`. Owner: icons sat off-centre, and connects and disconnects were told late.
- `src/win/devices.rs` hears USB plugs straight from Windows and only asks the device that spoke up. `src/win/battery.rs` remembers each device apart and asks all of them side by side. `--devices <file>` writes down for 90 seconds what is heard and when.
- `Icon.box` in `ui/controls.slint` keeps an icon centred at every scale. Give it the size of the box for every icon that is centred in one.
- A mouse or keyboard switched off behind its receiver looks the same as one that sleeps, so that isn't told.
- Later the same evening: the glass rim follows the notch's curves, Liquid Glass lost its blue, and Partial Glass is new.
- Next: time real connects on the owner's PC. The Ask Jarvis box replaced the Jarvis page the same evening. Its other half in Jarvis waits until the owner says so.

### 2027-01-01 · Claude (cloud) · Fixes from the owner's PC

- On `dev/v1.0.0` and `beta`. Build 1.1.0.011 was tried on the owner's PC with the hidden switches. Fixed after it: device groups (`src/win/devices.rs`), microphone and headphone icons (`src/bar.rs`), recordings twice too big (`src/win/record.rs`). Details are in the archive.
- 1.1.0.008 idled at 0.2% of one core and 212 MB. Compare the new build with it once the owner has restarted.
- Checks: tests on Linux, device tests under Wine, the encoder settings on the owner's PC in a separate trial.
- Next: the owner tries connecting a device and recording. Then Discord, which needs an application made by the owner.

### 2027-01-01 · Claude (cloud) · Recorder, devices and icons in colour

- On `dev/v1.0.0` and `beta`. New: `src/win/record.rs`, `pick.rs`, `devices.rs`, `src/film.rs`, `src/track.rs`. Details are in the archive.
- Hidden switches to check things on a real PC: `--record <file.mp4>` (main display for eight seconds), `--pick <file>` (lights the window under the mouse and reads the pixels back), `--batteries <file>` (also lists devices and their groups now).
- Wine can't record (no Direct3D capture) and doesn't draw the picker's dark and frame properly.
- Checks: 63 and 1 tests on Linux, picking and cancelling under Wine.
- Next: the owner tries all three. Then Discord, which needs an application made by the owner. Still asked: what the owner means by "controls".

### 2027-01-01 · Claude (cloud) · Windows notifications

- `src/win/notices.rs` listens and moves Windows' pop-up, `src/alerts.rs` lines them up for the notch. What the trials on the owner's PC showed is in the archive and at the top of `notices.rs`.
- Next: the owner tries it, then the screen recorder. It works like Windows' own (pick an area, window or display). Jarvis already has a clip recorder (`plugins/clips`: FFmpeg's `ddagrab`, saves the last 30 seconds), which is another thing and stays Jarvis's.
- Asked: what the owner means by "controls".

### 2027-01-01 · Claude (cloud) · Dashboard and clock page

- On `dev/v1.0.0` and `beta`. `src/board.rs` holds the rules of the grid, `src/home.rs` connects it, `ui/board.slint` draws every box (also used by the taskbar cards). `src/zones.rs` is the list of places.
- Decided by the owner: boxes are dragged in the notch at any time, and can be arranged in the app window too. Next come Windows notifications out of the notch (Everything, Apps I pick, or Off), then a screen recorder that uses Windows' own capture with our controls.
- The owner wants questions before anything new is built, now in AGENTS.md.
- The owner's taskbar icons slide in because Windows first draws the bar at the scale of the display below it (125%), seen in their recording. Not Nova Desk. Confirmed: setting that display to 100% stopped it.
- Pictures: `cargo run -- --demo <folder> home board=games.2.2+pc.2.1` picks the boxes.
- Checks: 61 and 1 tests on Linux, and the whole thing by mouse under Wine. Steam covers, batteries and a second display remain for the owner's PC.
- Next: notifications. First a small trial on the owner's PC: may an app without a package read them?

### 2027-01-01 · Claude (cloud) · Batteries of every brand

- On `dev/v1.0.0` and `beta`. About 50 brands in `src/brands.rs`, one row each. The HyperX headset and the AULA keyboard of the owner answer for real. Nothing else could be tried.
- To find out why a device is missing: `"Nova Desk.exe" --batteries <file>` lists what was heard and every spot on every device, without serial numbers. Add a row from that.
- The receiver `05ac:024f` is shared by several keyboard brands, so it is only called "Wireless keyboard".
- Look for sources with a free licence only. The biggest projects are GPL, and this repository has no licence yet, which is the owner's choice to make.
- Checks: 49 and 1 tests on Linux, 58 under Wine, and the real run above.
- Next: the owner restarts Nova Desk and looks at the batteries card. Then Discord, which needs an application made by the owner, then Spotify.

### 2027-01-01 · Claude (cloud) · Windhawk in one button

- The owner wants the Windows look to set itself up: no website, no mod names to copy. The Windows permission prompt is enough notice, so there is no extra question.
- `src/win/windhawk.rs` installs Windhawk 1.7.3 (fixed address and SHA-256, raise both together) and adds mods. `src/recipe.rs` reads a mod's header and starting settings. Both run in the administrator copy started with `--looks`.
- Windhawk 1.7 has no way in for other apps, so the mods are placed as its own window does it. When Windhawk 2 leaves beta, install that and use only its `windhawk-cli.exe`.
- ARM PCs get "Some parts couldn't be downloaded", because they need other files.
- Checks: tests on Linux and under Wine, settings compared with Windhawk 2's tool, and a real run on a clean GitHub Windows machine, where Windhawk's status files showed every mod loaded. That trial workflow is in commit history (`windhawk-trial.yml`), removed afterwards.
- Next: the owner tries the taskbar fixes and the beta. Then batteries of HyperX and AULA, Discord, Spotify.

### 2027-01-01 · Claude (cloud) · v1.1.0 released, taskbar fixes in beta

- v1.1.0 is released. The `beta` branch exists and publishes the newest code. The four taskbar fixes are on `dev/v1.0.0` and `beta`.
- Measured on the owner's PC: the taskbar window moves in steps of about 20 ms, 0.2 s in and 0.4 s out. Its icons slide for up to 0.9 s, and what UI Automation says during that is wrong. Hidden, it lies almost wholly on the display below, which has another scale (125%). That probably causes the icon slide, not Windhawk (fits the numbers, not tried).
- So `taskbar::seen` works out the place from the main display, `taskbar::moves` is told by Windows when the taskbar moves, and `Strip.slide` moves the contents inside a window that never leaves the main display.
- A card puts the taskbar in front (`taskbar::hides`, `strip.before`), because Windows only keeps it up then.
- Checks: 43 tests on Linux, 50 under Wine, frames of the slide with a stand-in taskbar. Giving the front back could not be checked under Wine.
- Next: hear from the owner how it feels on the real taskbar. Then batteries of HyperX and AULA, Discord, Spotify.

### 2027-01-01 · Claude (cloud) · Taskbar widgets and polish

- On `dev/v1.0.0`, build 1.0.0.009. Widgets on the taskbar: `src/bar.rs` (places, tested), `src/strip.rs` (behaviour, part of `app`), `src/win/taskbar.rs` (reads the taskbar through UI Automation), `src/win/battery.rs` (Bluetooth, Logitech HID++), `ui/strip.slint`, and `WidgetsPanel` in `ui/window.slint`.
- The taskbar's buttons report wrong places while it is hidden, so it is only read while all of it shows, and the last good answer is kept.
- A window hidden natively must lose `WS_EX_LAYERED` before it is shown again (`overlay::show`), or Wine never shows it.
- Also: pop-ups morph, Escape and clicks outside close the notch (`escapes` and `down` in `tick`), icons are shrunk to size, the graphics card reading is fixed, and the Home tab shows the app icon.
- Checked under Wine with a stand-in taskbar window of class `Shell_TrayWnd`. Debug builds read its child windows, because Wine's UI Automation finds nothing. Closing a card takes 2 seconds there, because Wine waits for a window manager that isn't there.
- Tried by the owner on the real taskbar: widgets, music and the mouse's battery work. Four problems are first on the roadmap: widgets jump while the icons slide in, they don't move with the taskbar, the taskbar hides when the mouse goes up to an open card, and the mouse's battery disappears after a while.
- Then released as v1.1.0, with the widgets behind the beta switch and the `beta` branch publishing betas.
- Next: those four fixes, at the owner's request after 18:00 Toronto time on January 1. Then the connections and batteries on the roadmap.

### 2027-01-01 · Claude (cloud) · Home page and scrolling

- On `dev/v1.0.0`. The notch now always opens on a home page with music, a clock, the date, apps and the next to-dos (`HomePage` in `ui/notch.slint`). It used to open on the last page.
- Scrollbars can be dragged or pressed (`Scrollbar` in `ui/controls.slint`), and the middle mouse button scrolls like in a browser, held or clicked (`start_pan` and `pan` in `src/app.rs`). Every place that scrolls needs a `Scrollbar`, because that is also what the middle button moves.
- Panels in the app window scroll now. Before this, the last pop-up switches under Alerts were cut off at the usual window size.
- The owner had the Jarvis project told about middle-button scrolling only. Nova Desk does nothing for that.
- Checked under Wine: home page, dragging the bar, holding and clicking the middle button in both windows.
- Next: widgets pinned to the taskbar, reusing the home page's.

### 2027-01-01 · Claude (cloud) · Dropping files on the notch

- On `dev/v1.0.0`. Holding a file over the notch opens the `drop` view with Keep, Copy and Convert (`DropPage` in `ui/notch.slint`, `file_over` to `converted` in `src/app.rs`). Winit gives no position during a drag, so the target comes from the mouse's own position. On the Files page a file still goes straight to the shelf.
- Converting: `src/convert.rs` says what can become what, `src/win/convert.rs` does it. Pictures go through Windows Imaging, sound and video through Windows' own transcoder, on a thread of their own. The result is saved beside the original and never over another file.
- Checked under Wine with a real drag from its file manager: highlight, drop, PNG to JPG, and the result on the shelf. A test converts pictures both ways. Sound and video can't be tried under Wine and need the owner's PC.
- The owner wants Nova Desk to be more than a notch, with widgets pinned to the taskbar. They chose the order: home page in the notch first, then the taskbar. Build the widgets so both can use them.
- Next: the home page (music, clock, favourite apps, the date with to-dos).

### 2027-01-01 · Claude (cloud) · Pop-ups and a movable notch

- On `dev/v1.0.0`. The owner picked three builds from reference videos, in this order: quick pop-ups in the small notch (done), dropping files on the notch, and a home page with widgets. They then asked to be able to move the notch (done).
- Pop-ups: `src/pills.rs` (names and words), `src/win/sounds.rs` (volume, microphone, headphones), `src/win/keys.rs` (`watch`: lock keys through raw input, charger), `Popped` in `ui/notch.slint`, switches in `AlertsPanel`. All of it is events. A pop-up that is off isn't asked for from Windows.
- Moving: `src/spot.rs`, and `grab` and `glide` in `src/app.rs`. The whole window moves. `App.corner` and `App.edge-left/right` tell the interface how to line up and shape a corner.
- Checked under Wine: dragging, snapping to the centre and both corners, reopening there, and that Caps Lock is heard (a test does this). Wine has no sound device or battery, so volume, mute, microphone, headphones and charging pop-ups have only been seen with made-up data. The owner has to confirm those on real Windows.
- Headphones show no battery level: Windows has no dependable, documented way to read it.
- Next: file targets when a file is dragged to the notch (keep, copy, convert), then the home page.

### 2027-01-01 · Claude (cloud) · NordStack Labs credit

- The app window says "Built by NordStack Labs" at the bottom of the sidebar, and the name opens the website (`App.open-maker`). It is blue in every theme (`Theme.link`) with a small arrow, as the owner asked. It is on `dev/v1.0.0` only, not in the v1.0.0 release.
- Checked in six themes in the demo. Test builds are now numbered from v1.0.0.
- Next: it goes out with the next release, when the owner asks for one.

### 2027-01-01 · Claude (cloud) · v1.0.0 release

- The owner asked for it: the old `main` is now `legacy-nova-desk` (commit `efc1647`), our code is `main`, `dev/v1.0.0` stays, and v1.0.0 is published through `release.yml`. PR #1 closed as merged.
- The release notes say that Discord calls and the Jarvis link are not in it. What was planned for v1.0.0 and isn't done is under "After v1.0.0" in the roadmap.
- Dropped the rule that treated an installed 1.0.0 as older than 0.9 builds.
- The app was mostly checked under Wine. On real Windows the look of Ctrl + R, the Steam page, lyrics, graphics numbers and dragging files out are still to be confirmed by the owner.
- The owner confirmed on their PC that the OneDrive move worked and the see-through box is gone.
- The published installer was downloaded and updated 0.9.0.031 under Wine. The in-app updater has not been tried against the real release yet: the owner was asked to use it.
- Next: the owner's feedback, then Discord calls, which need a Discord application from the owner.

### 2027-01-01 · Claude (cloud) · Graphify review on PR #1

- Fixed one finding: when Windows can't list the apps, the Apps page keeps its old list instead of going empty (`worker.rs`, `read_apps`). It compiles for Windows and the Linux tests pass. The failure itself was not reproduced.
- Checked and left alone: the file dialog gets a thread of its own, so its COM calls are balanced; the first processor reading is thrown away when the page opens; `--uninstall` is what Windows runs from Installed apps.
- Known and minor: games hidden by any Steam account on the PC start hidden, and a silent app opened while the mixer is open shows up only once it plays something or the page is opened again.
- Swapping a build into `Documents\Nova-Desk` while the app runs worked on the owner's PC with 0.9.0.031. This fix is not in that build.
- Next: the owner's feedback on 0.9.0.031, then include this fix in the next build.

### 2027-01-01 · Claude (cloud) · Ctrl + R

- Ctrl + R restarts Nova Desk while its window is in front or the mouse is on the open notch (`State::inside`). Everywhere else the keys stay with the other app. It is a normal keybind, so it can be changed or switched off. Restart in the tray menu does the same.
- The old copy shows a skeleton and starts a new one with what was open (`app::Place`). The new copy draws the same page in the same spot over it, then closes the old copy, takes the shortcuts and fades the page in. So nothing disappears in between, and there is no added wait.
- Checked under Wine frame by frame from the notch and from the window, with a double press, and with the mouse elsewhere, where nothing happened. Real Windows remains.

### 2027-01-01 · Claude (cloud) · Steam filter and clipboard scrolling

- The Steam page has Recent (played in the last 30 days), All and Hidden. Hidden starts from Steam's own hidden collection in `cloud-storage-namespace-1.json`, whose shape was checked on the owner's PC. Right-clicking a game hides or shows it in Nova Desk only (`games_hidden`), which wins over Steam. Steam's files are never written. Only installed games are listed.
- The Clipboard page scrolls through all 20 texts. Copying one leaves the list where it is, so "Copied" stays in view.
- Checked under Wine with made-up games and texts: each filter, hiding, showing again, saving the choice, scrolling to the last text and copying it.

### 2027-01-01 · Claude (cloud) · Dev builds without an installer

- The owner wants to press Restart and have the new build, as with Jarvis. The steps are in RELEASING.md. It needs write access to `Documents\Nova-Desk`, which was asked for.
- The folder is now `Documents\Nova-Desk`. Installing renames the old `nova-desk`, and paths are compared without regard to capitals (`is_home`).
- Done on the owner's PC with 0.9.0.027: one copy running from `Documents\Nova-Desk`, nothing in OneDrive, and the start-with-Windows entry follows. The file went to Downloads and a Remote Control session ran it with `--install`, because the folder itself wasn't connected yet.
- A build put in place that way corrects the version Windows lists for it (`update::clean_up`).

### 2027-01-01 · Claude (cloud) · Every Steam game

- Same branches, complete.
- The Steam page lists every installed game and scrolls, with a `ScrollMark` in the page's margin. Covers are read once and kept. `steam::cover` also looks in the folder named with a code that newer Steam versions use.
- Checked under Wine with eight made-up games: the wheel reaches the last one and covers show. The folder names match the real ones on the owner's PC.
- The Clipboard page scrolls the same way through all 20 kept texts.

### 2027-01-01 · Claude (cloud) · Out of OneDrive

- Same branches, complete.
- `update::home` is now `%USERPROFILE%\Documents\Nova-Desk`. It used to ask Windows for Documents, which is in OneDrive on the owner's PC. `cloud_copy` finds the old install, and `leave_cloud` removes our own files there after the new copy is in place, and again 5 seconds after each start in case a file was still in use. The shortcut, uninstall entry and start-with-Windows entry follow.
- Checked under Wine with Documents pointed at a made-up OneDrive folder: the old build installed there, the new one moved it, with one copy running afterwards. Not yet checked on real Windows.
- Next: the owner runs the new installer and tries the list in the entry below.

### 2027-01-01 · Claude (cloud) · Lyrics, Custom look, installer window, dev builds

- Branches `claude/project-thread-s8synq` (pull request 1 into `main`) and `dev/v1.0.0`, the dev branch. GitHub no longer builds on a push: the owner wants local builds, then commit and push. Both hold the same commits.
- Lyrics in the small notch and on the Music page (`src/lyrics.rs`, `media::words`), the focus timer in the small notch, a Quick buttons page, an X on files, how long ago something was copied, and Restart in the tray menu. Most ideas came from a video the owner shared of another notch app.
- Windows look has a Custom card in place of "Put back". Translucent now matches the owner's own Windhawk settings, including settings beyond the theme (`Piece::more`).
- The installer has a window. The first test builds called themselves 1.0.0, which made newer 0.9.0 builds look old, so the plain installer only reopened the old one. `update::offer` treats that 1.0.0 as old. Remove that line once 1.0.0 is released.
- Checks: `cargo test` passes on Linux and on GitHub's Windows machine. Under Wine: installing over an old 1.0.0, installing again, Restart, the file X, and the Windhawk changes against a made-up registry.
- Not checked on real Windows: lyrics with real songs, mute mic, the other quick buttons, dragging files out, recent apps, graphics numbers, download progress, idle use, and whether the blue bar is gone.
- Next: hear from the owner about that list, then blur behind the notch, then Discord calls (needs a Discord application from the owner), then the Nova Desk plugin for Jarvis.

### 2027-01-01 · Claude (cloud) · PC page, blue bar, repository

- Branch `claude/project-thread-s8synq`, pull request open against `main`.
- The repository moved to `Rip4Darkness/NovaDesk` and stays public. The old C# app is removed, the README is new, and GitHub builds the Rust app on a tag.
- New PC page with graphics card and video memory. Fixed the selector pill. The notch's window is now bare from the moment it is made, which should end the blue bar.
- Right-click choices for the timer, to-dos, files and apps, files that stay, recent apps from Windows' own list, a shorter mixer, and "Open on hover".
- Next: confirm on the owner's PC that dragging files out, recent apps and the mixer work, the blue bar is gone, the graphics numbers match Task Manager, measure idle use, then blur behind the notch and Discord calls.

### 2026-12-31 · Claude (cloud) · Windows side, window header, keybind switches, call circles

- Branch `claude/project-thread-s8synq`, in progress and pushed.
- The interface now runs on live Windows data (`src/app.rs`, `src/win/`). New: own window header, changeable keybinds with a switch each, status circles on call faces, installer and uninstaller.
- First run on a real PC: the app started, but Windhawk blurred the notch's whole window. Fixed since, and waiting for a check. The Windows look section was added after that run.
- Discord calls are not connected. That needs the owner to create a Discord application for its client ID.
- Checks: 14 tests pass on Linux. Under Wine, see ARCHIVE. Under Wine the app used about 60% of a core while idle, in the event loop rather than in drawing or our own timer. Measure this on real Windows before anything else.
- In Wine, maximise only works inside a virtual desktop (`wine explorer /desktop=...`), and there it covers the taskbar. Check the taskbar on real Windows.
- Next: confirm the fix on that PC, then check the Liquid Glass theme there, including the blur behind the app window.

### 2026-12-31 · Claude (cloud) · Rust rebuild started

- Branch `claude/project-thread-s8synq`, in progress.
- The whole interface is written in Slint and draws with made-up data. The logic behind it is being written.
- The owner asked for: Spotify-style music controls, green and red switches like Jarvis, the Jarvis tile only while Jarvis is running, and this folder structure.
- Checks: pictures of every page on Linux. Nothing has run on real Windows yet.
- Next: the Windows side (overlay, settings, live data), then a build on real Windows.
