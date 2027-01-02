# Nova Desk roadmap

Planned work only. Finished work moves to [ARCHIVE.md](ARCHIVE.md).

## After v1.0.0

Planned for v1.0.0 but not in it.

- **Quick controls** (owner): asked what they want in it, such as brightness, Wi-Fi, Bluetooth and Do Not Disturb.
- **Batteries, what is left** (owner wants every brand): about 50 brands are asked in `src/brands.rs`, learned from other people's notes and not tried on most of the devices. Each maker has its own way, so new ones are added one row at a time. Left out for now: devices that have to be switched to another mode to answer (Razer Barracuda, BlackShark V2 Pro 2023), those whose notes were unclear (Pulsar X2 V3, MSI, Delux, Sony INZONE, Poly, EPOS), and Astro A50. When someone's device is missing, `"Nova Desk.exe" --batteries <file>` writes down what it says about itself.
- **Spotify connection** (owner), optional beside the Windows media controls, which stay for every other player. It can add the exact song for lyrics, the queue, liking a song and choosing the device. On Spotify's Personal tier an app works for its owner, who needs Premium, and five people added by hand. Everyone else needs the Business tier, which takes a verified registered business (checked January 1, 2027 in Spotify's access tiers page). Decide how other people get it before building.
- **Windhawk setup on ARM PCs** (Snapdragon): Windhawk has separate `arm64` files for its mods, and `src/win/windhawk.rs` only gets the normal ones. Also try the rest of the app there. Before sharing widely.
- Taskbar widgets on the other displays' taskbars. Only the main one has them.
- **Discord, what is left:** testers, then Discord's approval for everyone. The call permissions are for approved partners only, and how to apply isn't documented, so the owner asks Discord's developer support.
- **Two app spots in the notch** (owner, January 2): the app pages (Discord, Steam, Spotify, ChatGPT, Claude, later more) are all available, and the person pins two of them to the top row. Our reading, told to the owner: music, timer and the other tools stay as they are, and the Discord page still shows during a call when it isn't pinned.
- **ChatGPT and Claude** (owner, January 2), as a dashboard widget or a page. Being asked: a box that opens the question in their app, alerts when Claude or Codex is done, or a full chat. Checked that day: Anthropic doesn't let other apps offer a Claude login or use somebody's plan, only an API key that is paid apart. OpenAI's "Sign in with ChatGPT" can use somebody's plan, for open source projects and chosen partners that register, so a licence for this repository comes first. `claude://claude.ai/new?q=` opens Claude's app with the question filled in, not sent. ChatGPT's own link isn't checked.
- **More connections** (owner, January 2). The chat apps are built (see the archive). Left: Spotify, which only allows the owner and 5 others without a review (what it should do is still open, since playing, skipping and lyrics already work), and Teams calls, which has a local connection of its own.
- **Less memory, next** (owner, January 2): a trial that draws the small notch on the processor and only loads the graphics driver when the notch or the app opens. Measure it on the owner's PC before keeping it. Risks: a short wait on opening, and Slint's own text drawing only covering some scripts.

## After the app

- **Nova Desk plugin for Jarvis:** a plugin in Jarvis's `plugins/` folder that lets Nova Desk use Jarvis's chat, clip recorder, reminders and Steam list, so nothing runs twice. The owner wants it all done together later, not now: the Ask Jarvis box, Jarvis's pop-ups and its chat and listening indicators. Don't touch the Jarvis repository before the owner says so.
