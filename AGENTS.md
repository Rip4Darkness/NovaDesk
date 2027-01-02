# Nova Desk project rules

## Keep project context current

Read [context/NOVA_DESK.md](context/NOVA_DESK.md) before starting work. It is the short current state and must stay short. Route updates by kind:

- **Planned work:** [context/ROADMAP.md](context/ROADMAP.md).
- **Finished features and fixes:** a bullet in [context/ARCHIVE.md](context/ARCHIVE.md) under the right version, with the intended outcome, what changed, checks and results, and what remains.
- **Releases and betas:** [context/RELEASING.md](context/RELEASING.md).
- **Design decisions:** [context/NOVA_DESK_DESIGN.md](context/NOVA_DESK_DESIGN.md). Read it before any interface work.

At the start of every session, read the newest entry in [context/NOVA_DESK_HANDOFF.md](context/NOVA_DESK_HANDOFF.md), check the branch and working tree, and continue from its next step unless the owner asks for something else. If you changed files, add an entry at the top of that log before you finish. When the owner says "handoff" or "sleep", follow the skill of that name.

## Skills

Claude reads `.claude/skills/`, Codex reads `.agents/skills/`. The two are identical: edit the Claude copy and run `tools/sync-skills.sh`. `cargo test` fails if they differ. Available: `design`, `motionify`, `unslop`, `app-lifecycle-qa`, `handoff`, `sleep`.

## This repository is public

Never commit credentials, real names, email addresses, PC names, private messages, or screenshots of real accounts. Use the demo mode's made-up data for pictures.

## Coding habits

- **Ask before building something new.** One short round of questions when the owner's idea can be read more than one way, never a guess at the whole feature. Small fixes need no questions: do them and name any assumption in the reply.
- **Keep it simple.** Build what was described with the least code that does it well. No unrequested options or abstractions.
- **Small edits.** Every changed line traces back to the request. Match the code around it.
- **Prove it.** For a bug, first write a test that fails because of it. For anything else, decide what "working" means and check it. Say whether you checked on Linux, under Wine or on real Windows.
- **Stay light.** This runs all day beside games. No browser engine, no busy loops, nothing polled while its page is closed if an event can do it.
- **No duplicate work.** If Jarvis already runs something on this PC (clip recorder, reminders, Steam list), Nova Desk asks Jarvis instead of running its own.
- **Never touch a game.** No hooking, injecting or reading game memory. Nova Desk is an ordinary window.

## Checks

- `cargo test` runs the logic tests.
- `cargo run -- --demo <folder>` draws every page with made-up data and saves PNGs, without Windows or any account.
- Windows code compiles from Linux with `cargo build --target x86_64-pc-windows-gnu`.
