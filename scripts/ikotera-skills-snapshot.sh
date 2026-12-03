#!/usr/bin/env bash
# Commit the current state of an agent's skills folder to its local git repo,
# so an automatic skill creation/improvement can be inspected and reverted.
# Usage: scripts/ikotera-skills-snapshot.sh [skills-dir]
# Default skills-dir: ~/.zeroclaw/agents/main/workspace/skills
set -euo pipefail

dir="${1:-$HOME/.zeroclaw/agents/main/workspace/skills}"
cd "$dir"
[ -d .git ] || { git init -q -b main . ; }
git add -A
if git diff --cached --quiet; then
    echo "skills: no changes"
else
    git commit -q -m "skills snapshot $(date '+%Y-%m-%d %H:%M:%S')"
    git log --oneline -1
fi
