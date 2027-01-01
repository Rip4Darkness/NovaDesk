---
name: sleep
description: Wrap up a Nova Desk session before the owner ends it or puts the PC to sleep. Commits this session's work, updates the handoff and context docs, pushes the current branch and checks that nothing is left behind. Use when the user says "sleep", "/sleep" or "push everything so I can work without my PC".
---

# Sleep

Running this skill is the owner's go-ahead to commit and push the current branch. Work in the repository root.

1. **State.** Run `git branch --show-current` and `git status -sb`. Commit this session's changes, one commit per logical change, after the checks that cover them (`cargo test`). If something is half-finished, say so in the subject. Never add, delete or stash files that aren't yours; list them.
2. **Handoff.** Follow the `handoff` skill and commit its docs.
3. **Push.** `git push origin <branch>`. Never force or rebase, never push `main`, and never create a tag or release. If the remote has commits you lack, fetch, report and stop.
4. **Check.** `git status -sb` must show nothing ahead of origin. Look at the branch's latest build in GitHub Actions and report a failure.
5. **Reply.** The commit, what was pushed, files that aren't on GitHub, and either "Safe to sleep" or what is blocking.
