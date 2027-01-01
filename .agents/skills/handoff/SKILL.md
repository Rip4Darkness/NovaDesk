---
name: handoff
description: Make the Nova Desk repository ready for another agent or model to pick up. Updates context/NOVA_DESK_HANDOFF.md, the short context/NOVA_DESK.md and, by kind, ROADMAP.md, ARCHIVE.md or RELEASING.md, checks the docs against git and commits them. Use when the user says "handoff", "/handoff", "update the handoff", or is switching chats, tools or models.
---

# Handoff

Leave the repository so a different agent (Claude Code, Codex, a cloud session) can continue with no access to this conversation. Work in the repository root.

This file exists twice and both copies must stay identical: `.claude/skills/handoff/SKILL.md` (Claude) and `.agents/skills/handoff/SKILL.md` (Codex). Edit the Claude copy, then run `tools/sync-skills.sh`.

## Ground rules

- Never delete, reset, restore, stash or discard anything, including files you don't recognise. Record them instead.
- Commit only the handoff docs, on the current branch. Never tag, merge, rebase, amend or switch branches.
- This repository is public. Never write credentials, tokens, real names, email addresses, PC names, private chats or file paths with a user name into it.
- Record only what this session or the repository shows. Don't call anything tested unless a check in this session confirmed it. Say whether a check ran on Linux, under Wine or on real Windows.

## 1. Read the real state

- `git branch --show-current`, `git status -sb`, `git log --oneline -10`, `git describe --tags --abbrev=0`, `git stash list`
- The newest entry in `context/NOVA_DESK_HANDOFF.md` and "Current state" in `context/NOVA_DESK.md`.

## 2. Add a handoff entry

Add one entry directly below the template in `context/NOVA_DESK_HANDOFF.md`, in the template's shape. If this session already wrote one, update it instead.

- Cover what git can't show: what the owner asked for and decided, what is in flight with the exact file to resume in, unpushed work, which checks ran and which are pending, and gotchas.
- End with one concrete next step, or the question the owner must answer first.
- Keep about ten entries. Move older ones verbatim to the top of `context/HANDOFF_ARCHIVE.md`. Never drop an entry.

## 3. Route everything else by kind

- `context/NOVA_DESK.md`: only the "Current state" lines, and one line in "Current app" when a feature ships. Keep it under about 8,000 characters.
- `context/ARCHIVE.md`: one bullet per feature or fix under its version: intended outcome, what changed (key files), checks and results, what is pending.
- `context/ROADMAP.md`: planned work.
- `context/RELEASING.md`: releases and betas.
- `context/NOVA_DESK_DESIGN.md`: design decisions.

## 4. Check the docs against git

- The active branch in the docs is the current branch, and every commit the new text cites exists.
- "Pushed" and "not pushed" match `git status -sb`.
- Every uncommitted file is committed or named in the entry.

## 5. Commit and reply

Stage only the docs you changed, by path, and commit with the subject `Handoff: <what this session did>`. Push only if the owner allowed pushing this branch. Reply in two or three short lines: the commit, what was recorded, anything left uncommitted, and this line for the next chat:

"Read the newest entry in context/NOVA_DESK_HANDOFF.md and continue from its next step."
