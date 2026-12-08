#!/usr/bin/env bash
# Keep the portable part of a ZeroClaw config dir ("teraclaw home") in git:
# the agents' skills and persona files are tracked in place, and the config is
# tracked as a sanitized template (portable/config.toml). Secrets, sessions,
# memory databases, state and caches are never tracked.
#
# Usage: scripts/ikotera-home.sh <command> [options]
#   init              make the config dir a git repo (allowlist .gitignore,
#                     pre-commit secret check); an existing skills/.git is
#                     moved aside, not deleted
#   export [-m msg]   refresh portable/config.toml from config.toml, check for
#                     secrets, commit tracked changes (skills, persona, config)
#   import            render config.toml from portable/config.toml for this
#                     machine (expands ~, keeps local-only secret lines, makes
#                     the claude working directory); run after `git clone`
#   status            show uncommitted changes and whether config.toml and the
#                     portable template differ
#   check             run the secret check over tracked and staged files
#
# Env: ZEROCLAW_HOME_DIR (default: ~/.zeroclaw)
# Works with bash, git, awk, sed and grep on macOS and Linux.
set -euo pipefail

home_dir="${ZEROCLAW_HOME_DIR:-$HOME/.zeroclaw}"
portable="portable/config.toml"

die() { echo "error: $*" >&2; exit 1; }

# A config line is "secret-ish" when its key names a credential or its value is
# an encrypted secret (enc2:...). Such lines never leave this machine.
secret_key_re='^[[:space:]]*[A-Za-z0-9_.-]*(token|tokens|secret|password|passwd|api_key|apikey|private_key|bearer|cookie|credential)[A-Za-z0-9_.-]*[[:space:]]*='

# Content that must never be committed (checked on every staged file).
leak_re='(enc2:|sk-ant-[A-Za-z0-9_-]{10,}|sk-[A-Za-z0-9]{32,}|gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{20,}|xox[abprs]-[A-Za-z0-9-]{10,}|AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]*PRIVATE KEY-----)'

gitignore_body() {
  cat <<'EOF'
# teraclaw home: allowlist. Only skills, persona files and the sanitized
# config template are tracked. Everything else in the ZeroClaw config dir
# (config.toml with tokens, .secret_key, data/ with memory and sessions,
# state, caches, claude-cwd) stays local.
/*
!/.gitignore
!/README.md
!/portable/
!/agents/
/agents/*/*
!/agents/*/workspace/
/agents/*/workspace/*
!/agents/*/workspace/*.md
!/agents/*/workspace/skills/
/agents/*/workspace/skills/.history/
/agents/*/workspace/skills/.archive/
.DS_Store
EOF
}

readme_body() {
  cat <<'EOF'
# teraclaw home

The portable part of this ZeroClaw config dir, kept in git by
`scripts/ikotera-home.sh` (ikotera/zeroclaw fork).

- Tracked: `agents/<alias>/workspace/skills/` (the agents' skills),
  `agents/<alias>/workspace/*.md` (persona files), `portable/config.toml`
  (config.toml without tokens or encrypted values, `$HOME` written as `~`).
- Not tracked: `config.toml`, `.secret_key`, `data/` (memory, sessions,
  state, devices, gateway tokens), `claude-cwd/`, skill version history
  (`skills/.history/`), anything else an agent writes in its workspace.

On another machine: `git clone <remote> ~/.zeroclaw`, then
`scripts/ikotera-home.sh import`, then log in to `claude` and run
`zeroclaw status`.
EOF
}

pre_commit_body() {
  cat <<EOF
#!/usr/bin/env bash
# teraclaw home: refuse commits that would carry secrets or local-only files.
set -euo pipefail
bad=0
while IFS= read -r f; do
  case "\$f" in
    config.toml|.secret_key|data/*|*.db|*.db-*|*auth-profiles*|*.token|claude-cwd/*)
      echo "pre-commit: refusing local-only file: \$f" >&2; bad=1; continue ;;
  esac
  if git show ":\$f" 2>/dev/null | grep -Eq '$leak_re'; then
    echo "pre-commit: secret-like content in \$f" >&2; bad=1
  fi
  if [ "\$f" = "$portable" ] && git show ":\$f" | grep -Eiq '$secret_key_re'; then
    echo "pre-commit: credential key in \$f" >&2; bad=1
  fi
done < <(git diff --cached --name-only --diff-filter=ACMR)
exit \$bad
EOF
}

# Drop secret-ish lines and write $HOME-absolute strings as "~/...".
sanitize_config() {
  awk -v home="$HOME" -v key_re="$secret_key_re" '
    {
      line = $0
      if (line ~ key_re || index(line, "enc2:") > 0) {
        split(line, kv, "=")
        gsub(/[[:space:]]/, "", kv[1])
        print "ikotera-home: left out " kv[1] > "/dev/stderr"
        next
      }
      gsub("\"" home "/", "\"~/", line)
      gsub("\"" home "\"", "\"~\"", line)
      print line
    }' "$1"
}

secret_scan_paths() {
  local found=0 f
  for f in "$@"; do
    [ -f "$f" ] || continue
    if grep -Eq "$leak_re" "$f"; then echo "secret-like content: $f" >&2; found=1; fi
  done
  return $found
}

cmd_init() {
  cd "$home_dir" || die "no config dir: $home_dir"
  if [ ! -d .git ]; then
    git init -q -b main .
  fi
  [ -f .gitignore ] || gitignore_body > .gitignore
  [ -f README.md ] || readme_body > README.md
  pre_commit_body > .git/hooks/pre-commit
  chmod 755 .git/hooks/pre-commit
  # An earlier per-folder skills repo would hide the skills from this repo.
  local nested stamp
  stamp=$(date +%Y%m%d%H%M%S)
  for nested in agents/*/workspace/skills/.git; do
    [ -d "$nested" ] || continue
    mkdir -p .home-migrated
    local alias_name
    alias_name=$(echo "$nested" | cut -d/ -f2)
    mv "$nested" ".home-migrated/skills-git-$alias_name-$stamp"
    echo "moved $nested to .home-migrated/skills-git-$alias_name-$stamp (kept)"
  done
  cmd_export -m "teraclaw home: initial import"
}

cmd_export() {
  local msg="teraclaw home snapshot $(date '+%Y-%m-%d %H:%M:%S')"
  if [ "${1:-}" = "-m" ]; then msg="$2"; fi
  cd "$home_dir" || die "no config dir: $home_dir"
  [ -d .git ] || die "not initialised; run: $0 init"
  if [ -f config.toml ]; then
    mkdir -p portable
    sanitize_config config.toml > "$portable.tmp"
    mv "$portable.tmp" "$portable"
  fi
  git add -A
  secret_scan_paths $(git diff --cached --name-only --diff-filter=ACMR) \
    || die "secret check failed; nothing committed (git reset to unstage)"
  if git diff --cached --quiet; then
    echo "home: no changes"
  else
    git commit -q -m "$msg"
    git log --oneline -1
  fi
}

# Render config.toml from the template: "~/" becomes $HOME, and secret-ish
# lines of an existing local config.toml are carried into the same section.
render_config() {
  local template="$1" existing="$2"
  awk -v home="$HOME" -v key_re="$secret_key_re" -v first="$existing" '
    FILENAME == first {
      if ($0 ~ /^[[:space:]]*\[/) { sec = $0; next }
      if ($0 ~ key_re || index($0, "enc2:") > 0) { keep[sec] = keep[sec] $0 "\n"; order[++n] = sec }
      next
    }
    {
      line = $0
      gsub("\"~/", "\"" home "/", line)
      gsub("\"~\"", "\"" home "\"", line)
      if (line ~ /^[[:space:]]*\[/) {
        if (cur in keep) { printf "%s", keep[cur]; done[cur] = 1 }
        cur = line
      }
      print line
    }
    END {
      if (cur in keep && !(cur in done)) { printf "%s", keep[cur]; done[cur] = 1 }
      for (i = 1; i <= n; i++) {
        s = order[i]
        if (!(s in done)) { print ""; if (s != "") print s; printf "%s", keep[s]; done[s] = 1 }
      }
    }' "$existing" "$template"
}

cmd_import() {
  cd "$home_dir" || die "no config dir: $home_dir (git clone <remote> $home_dir first)"
  [ -f "$portable" ] || die "no $portable in $home_dir"
  local existing=/dev/null
  if [ -f config.toml ]; then
    cp -p config.toml "config.toml.bak-$(date +%Y%m%d%H%M%S)"
    existing=config.toml
  fi
  render_config "$portable" "$existing" > config.toml.tmp
  mv config.toml.tmp config.toml
  chmod 600 config.toml
  # The claude_cli working directory must exist and stay private.
  local dir
  while IFS= read -r dir; do
    [ -n "$dir" ] || continue
    mkdir -p "$dir"
    chmod 700 "$dir"
  done < <(sed -n 's/^[[:space:]]*working_directory[[:space:]]*=[[:space:]]*"\(.*\)"[[:space:]]*$/\1/p' config.toml)
  if [ -d .git ]; then
    pre_commit_body > .git/hooks/pre-commit
    chmod 755 .git/hooks/pre-commit
  fi
  echo "config.toml rendered for $HOME"
}

cmd_status() {
  cd "$home_dir" || die "no config dir: $home_dir"
  [ -d .git ] || die "not initialised; run: $0 init"
  git status --short
  if [ -f config.toml ] && [ -f "$portable" ]; then
    if sanitize_config config.toml 2>/dev/null | diff -q - "$portable" >/dev/null; then
      echo "config: portable template is up to date"
    else
      echo "config: config.toml changed since the last export (run: $0 export)"
    fi
  fi
}

cmd_check() {
  cd "$home_dir" || die "no config dir: $home_dir"
  secret_scan_paths $(git ls-files) $(git diff --cached --name-only) && echo "check: no secret-like content"
}

case "${1:-}" in
  init) shift; cmd_init "$@" ;;
  export) shift; cmd_export "$@" ;;
  import) shift; cmd_import "$@" ;;
  status) shift; cmd_status "$@" ;;
  check) shift; cmd_check "$@" ;;
  *) sed -n '2,20p' "$0"; exit 2 ;;
esac
