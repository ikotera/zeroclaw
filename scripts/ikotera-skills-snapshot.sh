#!/usr/bin/env bash
# Record the current skills (and the rest of the teraclaw home) in git.
# Since ikotera-v0.7.0 the skills are tracked by the config-dir repo that
# scripts/ikotera-home.sh manages; this wrapper is kept for old habits.
# Usage: scripts/ikotera-skills-snapshot.sh
set -euo pipefail
exec "$(dirname "${BASH_SOURCE[0]}")/ikotera-home.sh" export "$@"
