#!/bin/sh
# Claude reads .claude/skills and Codex reads .agents/skills. Edit the Claude copies, then run this.
cd "$(dirname "$0")/.." && mkdir -p .agents/skills && cp -R .claude/skills/. .agents/skills/
