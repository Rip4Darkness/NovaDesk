# Nova Desk roadmap

Planned work only. Finished work moves to [ARCHIVE.md](ARCHIVE.md).

## After v1.0.0

Planned for v1.0.0 but not in it. The app says that calls come later.

- **Taskbar widgets on the owner's real taskbar, first** (owner, January 1, 2027, on build 1.0.0.009):
  - When the hidden taskbar opens, its icons come in from the left and slide to the centre. Widgets follow those passing places, cover icons for a moment, then jump. They must wait for the icons to settle, or keep the last settled places. Not known yet whether Windhawk or Windows causes the slide.
  - Widgets must rise and leave together with the taskbar, not appear on their own once it is there.
  - With a card open, moving the mouse from the taskbar up onto the card makes the taskbar hide. It has to stay until the card is closed.
  - The mouse's battery showed 68% and two minutes later "No batteries found". It came back a minute later. Probably a missed answer, maybe because G HUB asks at the same time (not checked). Keep the last level of a device that is still plugged in or paired.
  - The batteries card lists devices that are off at the bottom, greyed out with their last level. Windows already keeps it for Bluetooth ones.
- **Batteries of more brands** (owner): HyperX and Razer next to the Logitech and Bluetooth devices that work now. Windows gets no level from HyperX headsets or nameless 2.4 GHz dongles, so each brand needs its own way in: ask the device directly, or ask the brand's own app if it is installed and shares it. Start with the owner's HyperX Cloud III S. Work out the messages ourselves, because the known HyperX code is GPL. The nameless dongle is probably the owner's AULA F75 Max keyboard (not checked). A paid app, Battery Control, shows levels for both, so both do answer: use its numbers to check ours, and work the messages out from USB traffic, not from its code.
- **Spotify connection** (owner), optional beside the Windows media controls, which stay for every other player. It can add the exact song for lyrics, the queue, liking a song and choosing the device. On Spotify's Personal tier an app works for its owner, who needs Premium, and five people added by hand. Everyone else needs the Business tier, which takes a verified registered business (checked January 1, 2027 in Spotify's access tiers page). Decide how other people get it before building.
- Taskbar widgets on the other displays' taskbars. Only the main one has them.
- **Discord connection** (owner): who is in the call, mute, deafen, leave, alerts. Through the Discord app on the PC, never a bot. Needs a Discord application made by the owner.
- Real blur behind the notch in the Liquid Glass theme. The app window asks Windows for blur already, but the notch is only see-through, because blur would cover its whole empty window.

## After the app

- **Nova Desk plugin for Jarvis:** a plugin in Jarvis's `plugins/` folder that lets Nova Desk use Jarvis's chat, clip recorder, reminders and Steam list, so nothing runs twice.
