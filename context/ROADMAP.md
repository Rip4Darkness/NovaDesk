# Nova Desk roadmap

Planned work only. Finished work moves to [ARCHIVE.md](ARCHIVE.md).

## After v1.0.0

Planned for v1.0.0 but not in it. The app says that calls come later.

- **Windows notifications from the notch** (owner, January 1, 2027): they grow out of the notch. A setting in Alerts: Everything, Apps I pick, or Off so Windows shows them as usual. Starts on Off. First check on a real PC that an app without a package may read them (`UserNotificationListener`; `NotificationChanged` may not work, reading the list does in other projects), and that Windows' own pop-ups can be switched off per app and always put back.
- **Screen recorder in the notch** (owner): Windows' own capture and encoding with our controls: record, pause, stop and a timer in the small notch, and the video on the Files page. Snipping Tool can't be controlled by other apps. Check first what Jarvis's clip recorder already does.
- **Quick controls** (owner): asked what they want in it, such as brightness, Wi-Fi, Bluetooth and Do Not Disturb.
- **Batteries, what is left** (owner wants every brand): about 50 brands are asked in `src/brands.rs`, learned from other people's notes and not tried on most of the devices. Each maker has its own way, so new ones are added one row at a time. Left out for now: devices that have to be switched to another mode to answer (Razer Barracuda, BlackShark V2 Pro 2023), those whose notes were unclear (Pulsar X2 V3, MSI, Delux, Sony INZONE, Poly, EPOS), and Astro A50. When someone's device is missing, `"Nova Desk.exe" --batteries <file>` writes down what it says about itself.
- **Spotify connection** (owner), optional beside the Windows media controls, which stay for every other player. It can add the exact song for lyrics, the queue, liking a song and choosing the device. On Spotify's Personal tier an app works for its owner, who needs Premium, and five people added by hand. Everyone else needs the Business tier, which takes a verified registered business (checked January 1, 2027 in Spotify's access tiers page). Decide how other people get it before building.
- **Windhawk setup on ARM PCs** (Snapdragon): Windhawk has separate `arm64` files for its mods, and `src/win/windhawk.rs` only gets the normal ones. Also try the rest of the app there. Before sharing widely.
- Taskbar widgets on the other displays' taskbars. Only the main one has them.
- **Discord connection** (owner): who is in the call, mute, deafen, leave, alerts. Through the Discord app on the PC, never a bot. Needs a Discord application made by the owner.
- Real blur behind the notch in the Liquid Glass theme. The app window asks Windows for blur already, but the notch is only see-through, because blur would cover its whole empty window.

## After the app

- **Nova Desk plugin for Jarvis:** a plugin in Jarvis's `plugins/` folder that lets Nova Desk use Jarvis's chat, clip recorder, reminders and Steam list, so nothing runs twice.
