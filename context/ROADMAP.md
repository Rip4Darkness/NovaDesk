# Nova Desk roadmap

Planned work only. Finished work moves to [ARCHIVE.md](ARCHIVE.md).

## After v1.0.0

Planned for v1.0.0 but not in it. The app says that calls come later.

- **Batteries of more brands** (owner): HyperX and Razer next to the Logitech and Bluetooth devices that work now. Windows gets no level from HyperX headsets or nameless 2.4 GHz dongles, so each brand needs its own way in: ask the device directly, or ask the brand's own app if it is installed and shares it. Start with the owner's HyperX Cloud III S. Work out the messages ourselves, because the known HyperX code is GPL. The nameless dongle is probably the owner's AULA F75 Max keyboard (not checked). A paid app, Battery Control, shows levels for both, so both do answer: use its numbers to check ours, and work the messages out from USB traffic, not from its code.
- **Spotify connection** (owner), optional beside the Windows media controls, which stay for every other player. It can add the exact song for lyrics, the queue, liking a song and choosing the device. On Spotify's Personal tier an app works for its owner, who needs Premium, and five people added by hand. Everyone else needs the Business tier, which takes a verified registered business (checked January 1, 2027 in Spotify's access tiers page). Decide how other people get it before building.
- **Windhawk setup on ARM PCs** (Snapdragon): Windhawk has separate `arm64` files for its mods, and `src/win/windhawk.rs` only gets the normal ones. Also try the rest of the app there. Before sharing widely.
- Taskbar widgets on the other displays' taskbars. Only the main one has them.
- **Discord connection** (owner): who is in the call, mute, deafen, leave, alerts. Through the Discord app on the PC, never a bot. Needs a Discord application made by the owner.
- Real blur behind the notch in the Liquid Glass theme. The app window asks Windows for blur already, but the notch is only see-through, because blur would cover its whole empty window.

## After the app

- **Nova Desk plugin for Jarvis:** a plugin in Jarvis's `plugins/` folder that lets Nova Desk use Jarvis's chat, clip recorder, reminders and Steam list, so nothing runs twice.
