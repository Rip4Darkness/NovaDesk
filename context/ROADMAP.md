# Nova Desk roadmap

Planned work only. Finished work moves to [ARCHIVE.md](ARCHIVE.md).

## Asked for on January 2, 2027, for the next build or later

- **People being rung in a Discord call** (owner, from a recording of Discord): their picture beside the others, dimmed to about 40%, with a thin light ring that starts at its edge, grows about 15% and fades in 0.9 s, twice, then about a second of rest. Full brightness and no ring once they pick up. Discord's documentation has nothing about who is rung, so first write down which fields (names only) a private call really sends. If it lists its people, show those who haven't joined, and fade them out after a while.
- **Discord activity** (owner): "Nova Desk" on the person's profile with a button to the website. Planned as a switch under Connections, hidden while a game runs. Discord never shows somebody their own button. Not verified yet: whether it works for people who aren't testers.
- **Signing** (owner): Microsoft's Artifact Signing, for individuals in Canada too, about $10 a month. The owner signs up and proves who they are, then it goes into the builds. The warning stays until enough people have downloaded it.
- **Source private, maybe sold later** (owner): never with a GitHub key in the app, since it could read the source. Decided: a public repository with only the installers, which the owner creates. One release has to point the updater there before this one goes private, or every installed copy stops finding updates. Slint's free licence then needs its badge on the download page or in the app.
- **Clips for the website** (owner), once the new drawing is on their PC, and two promo videos, which are made elsewhere.

## After v1.0.0

Planned for v1.0.0 but not in it.

- **Quick controls** (owner): asked what they want in it, such as brightness, Wi-Fi, Bluetooth and Do Not Disturb.
- **Batteries, what is left** (owner wants every brand): about 50 brands are asked in `src/brands.rs`, learned from other people's notes and not tried on most of the devices. Each maker has its own way, so new ones are added one row at a time. Left out for now: devices that have to be switched to another mode to answer (Razer Barracuda, BlackShark V2 Pro 2023), those whose notes were unclear (Pulsar X2 V3, MSI, Delux, Sony INZONE, Poly, EPOS), and Astro A50. When someone's device is missing, `"Nova Desk.exe" --batteries <file>` writes down what it says about itself.
- **Spotify connection** (owner), optional beside the Windows media controls, which stay for every other player. It can add the exact song for lyrics, the queue, liking a song and choosing the device. On Spotify's Personal tier an app works for its owner, who needs Premium, and five people added by hand. Everyone else needs the Business tier, which takes a verified registered business (checked January 1, 2027 in Spotify's access tiers page). Decide how other people get it before building.
- **Windhawk setup on ARM PCs** (Snapdragon): Windhawk has separate `arm64` files for its mods, and `src/win/windhawk.rs` only gets the normal ones. Also try the rest of the app there. Before sharing widely.
- Taskbar widgets on the other displays' taskbars. Only the main one has them.
- **Discord, what is left:** testers, then Discord's approval for everyone. The call permissions are for approved partners only, and how to apply isn't documented, so the owner asks Discord's developer support.
- **ChatGPT and Claude, later:** answers inside the notch. Checked January 2: Anthropic doesn't let other apps offer a Claude login or use somebody's plan, only an API key that is paid apart. OpenAI's "Sign in with ChatGPT" can use somebody's plan, for open source projects and chosen partners that register, so a licence for this repository comes first.
- **Spotify for everyone:** the connection is on Spotify's Personal tier, for the owner and 5 people added under User Management, and not for commercial use. More needs the Business tier: a registered business, checked, and an approval.
- **Teams calls**, which has a local connection of its own. The chat apps are built (see the archive).
- **Less memory** (owner, January 2): written, by drawing without the graphics card. Still to do: measure the real app on the owner's PC and try it on a slow one and at 200% scaling, where drawing takes longer. Aim: 2 to 15 MB with only the small notch, 50 to 100 MB with everything open.

## After the app

- **Nova Desk plugin for Jarvis:** a plugin in Jarvis's `plugins/` folder that lets Nova Desk use Jarvis's chat, clip recorder, reminders and Steam list, so nothing runs twice. The owner wants it all done together later, not now: the Ask Jarvis box, Jarvis's pop-ups and its chat and listening indicators. Don't touch the Jarvis repository before the owner says so.
