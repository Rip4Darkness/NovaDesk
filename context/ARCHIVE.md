# Nova Desk archive

Detail for finished work, by version. Search with grep.

## After v1.1.0 (beta)

- **Windows notifications out of the notch** (owner): Alerts has a choice of Windows (starts there), All apps, or I pick. A click opens the app, the x clears it from Windows' list. Two trials on the owner's PC: an app without a package may read them, `NotificationChanged` fails with "Element not found", the `ShowBanner` registry value is ignored, and moving Windows' pop-up off the screen works without a flash and leaves nothing behind (`src/win/notices.rs`). Buttons inside a notification can't be pressed by another app. The notch side is checked under Wine, the joined whole remains for the owner's PC.
- **Your own dashboard** (owner): the boxes of the home page can be dragged, resized, added and removed, in the notch and in a new Dashboard section of the app window. 12 kinds: music, clock, calendar, apps, to-do, Steam games, this PC, batteries, storage, focus timer, clipboard and quick buttons. Checked under Wine with a real mouse, in the notch and the window, with scrolling. Steam, covers and batteries need the owner's PC.
- **Clock page with time zones** (owner): a click on the clock opens it, and cities are added by typing a city or country. Daylight saving comes from the `chrono-tz` crate. Checked under Wine and tested.
- **Settings icon** is a toothed cog. It looked like a sun.
- **Widgets move with the taskbar:** they rise and sink with it, keep their last settled places while its icons slide in, and only move once two looks at the taskbar agree. Checked frame by frame under Wine with a stand-in taskbar that slides, and tested. The owner's PC remains.
- **The taskbar stays while a card is open:** opening a card puts a self-hiding taskbar in front, closing it gives the front back. Under Wine only the first half could be seen. The owner's PC remains.
- **Batteries keep their last level:** a device that misses answers keeps its level for half an hour, then counts as off. Devices that are off are listed last in the card, grey. Tested for the remembering. Real devices remain.

- **Batteries of about 50 brands** (owner asked for every brand): `src/brands.rs` has one row for each kind of device with the question it understands and how to read its answer, and `src/win/battery.rs` finds the devices and talks to them. Only questions that change nothing on a device, and only to devices in the list. Keyboards are asked every five minutes, the rest every minute. What was learned from whom is in `THIRD_PARTY_NOTICES.md`; GPL projects were left unread. On the owner's PC the HyperX Cloud III S (37%) and the AULA F75 Max (100%) answered the first time, five devices in 4 seconds. The Logitech mouse didn't answer that time and is probably asleep. Comparing with another app's numbers and every other brand on a real device remain. The AULA doesn't say whether it is charging.

- **One button Windhawk setup:** "Install and apply" gets Windhawk 1.7.3 from its own GitHub release, checked against a fixed SHA-256, and adds the mods from Windhawk's catalogue the way Windhawk 1.7 does it itself (`src/win/windhawk.rs`, `src/recipe.rs`). Windhawk 2 uses its own command line tool. Nothing of Windhawk or its mods is shipped with Nova Desk: Windhawk is GPL-3.0 and some mods name no licence, so they are only downloaded from their own place. Starting settings compared with Windhawk's own tool: the same. Then run for real on a clean Windows machine at GitHub: 30 seconds from no Windhawk to all seven mods running. How the looks appear on a normal Windows 11 PC that had no Windhawk remains.

## v1.1.0 (January 1, 2027)

- **Credit:** "Built by NordStack Labs" at the bottom of the app window's sidebar, with a link to the website. Checked in six themes in the demo.

- **Quick pop-ups:** volume, mute, microphone, Caps Lock, Num Lock, headphones and charging show in the small notch for a moment, each with a switch and a preview under Alerts. Caps Lock checked under Wine, the rest as pictures. Real Windows remains.
- **Home page:** the notch opens on one page with music, a clock, the date, pinned and recent apps, and the next three to-dos. Checked under Wine.
- **Scrolling:** scrollbars that can be dragged, scrolling with the middle mouse button, and panels in the app window that scroll when they don't fit. Checked under Wine.
- **Dropping files:** holding a file over the notch offers Keep, Copy and Convert. Pictures become PNG or JPG, sound MP3, M4A or WAV, and video MP4 or MP3. Pictures checked under Wine with a real drag. Sound and video need real Windows.
- **Movable notch:** drag the open notch by the handle at its top. It snaps to the centre and to both corners, where it takes a shape of its own, and stays where it was left. Checked under Wine.
- **Graphics card reading:** some PCs list one card twice, once as a copy without counters. The page now picks the one Windows really counts. Tested with made-up counters. The owner's PC remains.
- **Taskbar widgets:** music, processor, memory, graphics, storage, batteries, timer and to-do on the free part of the taskbar, each with a card. Dragged along the bar, lockable, and hidden with the taskbar or behind a fullscreen app. Checked under Wine with a stand-in taskbar: layout, dragging, lock, hide and return, cards, and clicks going through. A real taskbar, real batteries and Windhawk remain.
- **Smoother pop-ups:** the time and the pop-up trade places while the notch changes width, where the text used to vanish at once. Checked frame by frame under Wine.
- **Closing the notch:** Escape or a click outside makes it small. Checked under Wine.
- **Sharp icons:** app icons, covers and file previews are shrunk to the exact size they are drawn at (`src/shrink.rs`). Tested for the shrinking itself. Real icons remain.

## v1.0.0 (January 1, 2027)

- **Interface:** every notch page and settings panel exists in Slint and draws with made-up data (`ui/`, `src/demo.rs`). Checked as pictures on Linux only.
- **Windows side:** the overlay, settings, keybinds, music, volume, clipboard, files, apps, PC usage, Steam, reminders, tray, installer and updater are connected (`src/app.rs`, `src/win/`). Checked under Wine: start, hover, click, Alt+N, maximise and restore, installing, a second start and uninstalling. Everything else still needs real Windows.
- **Installer window:** the installer shows the version on the PC, the newest one and each step, and can check for updates. Checked under Wine over an old install. The download needs a real release to check.
- **Out of OneDrive:** it installs in the Documents folder on the PC itself, beside Jarvis, even when Windows keeps Documents in OneDrive, and moves an older copy out. Checked under Wine with a made-up OneDrive folder. Real Windows remains.
- **Steam page:** shows every installed game and scrolls, and finds covers in the folders newer Steam versions use. Checked under Wine with made-up games. Recent, All and Hidden filters, with Steam's own hidden games and a right-click to hide or show. Real covers remain to be checked. The Clipboard page scrolls through all 20 kept texts the same way.
- **Ctrl + R:** restarts Nova Desk from its window or the open notch and comes back to the same page, with a skeleton while it loads. Checked under Wine. Real Windows remains.
- **Quick buttons, file X, copy times, Restart:** pages and tray menu. Checked under Wine or as pictures. The quick buttons' actions need real Windows.
- **Lyrics:** a button on the Music page shows the song's cover and the line being sung in the small notch, in step with the song (`src/lyrics.rs`). Reading, timing and matching are tested. Real songs still need checking on Windows.
- **Custom look:** the person's own Windhawk settings are a choice of their own, selected until they pick another, and are put back exactly. Checked under Wine with a made-up registry.
- **Keybinds:** changeable, resettable and switchable. A switched-off shortcut was checked under Wine to do nothing.
- **Windows look:** sets up seven Windhawk mods for four looks (`src/looks.rs`, `src/win/looks.rs`). Windhawk 1.7 and 2.0 keep mods in the same registry key, `HKLM\SOFTWARE\Windhawk\Engine\Mods\<id>`. Only 2.0 has `windhawk-cli.exe`, which can add missing mods. Changes run in a second copy of the app started as administrator with `--looks`. Checked under Wine: apply, change look, put back, and refusing bad input. The 2.0 tool was run in Wine too and writes the same values. Not yet tried against a running Windhawk.
- **Settings window:** redrawn with cards, keycaps and look previews. The title bar could stop dragging after one short click (winit believes the drag never ended), so Nova Desk now starts the drag itself. Minimise did nothing after a restore, because Slint's own `minimized` stayed true. Both checked under Wine.
- **Tray icon:** the blue tile, drawn for each tray size instead of shrunk from a large picture.
- **Installer names and behaviour:** the same as Jarvis, see RELEASING.
- **Right-click in the notch:** change the timer's length, edit or delete a to-do, copy or remove a file, pin an app. The choices appear in place of the item, so there is no menu window to take the keyboard.
- **Files page:** keeps up to 20 files between starts, and a file can be dragged out as a copy. Under Wine the drag starts and ends cleanly, but dropping into another app needs a check on real Windows.
- **Apps page:** pinned apps, then the latest opened ones from the list Windows keeps for its Start menu (UserAssist). Needs a check on real Windows.
- **Volume page:** only apps that have a window open or are making sound, with their icons. Needs a check on real Windows.
- **PC page:** four boxes with filled line graphs (processor, memory, graphics card, video memory), read twice a second while the page is open. The graphics numbers use the Windows counters behind Task Manager. Two boxes when there is no graphics card. The logic has tests, but real graphics numbers still need a check on Windows.
- **Selector pill outside its row (fixed):** `Segment` drew its pill one cell to the left when nothing was picked.
- **Blue bar across the notch (cause is a best guess, needs a check on the PC that had it):** the notch's window was made with a title bar style that was only taken off a moment later. `overlay::bare_from_the_start` now takes it off while the window is being made, and stops Windows from drawing a frame.
- **Blurred box over the screen (fixed and confirmed on the PC that had it):** Windhawk's Translucent Windows blurred the notch's whole, mostly empty window, because winit gives every window a title bar style. The notch now has no frame styles, and any effect put on it is cleared once.
- **App list survives a failed read.** When Windows could not list the apps, the Apps page went empty until the next good read. It now keeps the old list. Compiles for Windows, Linux tests pass; the failure was not reproduced.
