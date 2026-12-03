<!-- 日本語要約（PR 本文には含めない）
- ブランチ: feat/providers-claude-cli（refactor/acp-cli-run-bounded-child の上に 2 commit: 提供元本体 + 枠タグのエスケープ）。stacked なので、先に refactor の PR を出し、番号が決まったら本文の `Depends on #TBD` を差し替える。
- 内容: 公式の `claude` を stream-json で 1 問い合わせごとに起動する提供元 `claude_cli`。組み込みの道具・設定・MCP は固定の引数で無効、権限は拒否、環境変数は許可リスト、プロセスグループごと終了。道具呼び出しは本家の XML 方式。
- 関連 issue: 新機能そのものの issue は見つからなかった（#3878 は旧 `claude-code` 提供元の文脈喪失で closed、#2990 は closed）。出す前に feature issue を立てるか、本家のテンプレートで「提案」として出すかは利用者が決める。本家は大きい機能追加で事前の議論（RFC / issue）を好む可能性がある（推測。docs/book/src/contributing/rfcs.md を要確認）。
- 本家に確認したい論点（本文の末尾にも書いた）: (1) ユーザー自身の Claude Code ログインを公式バイナリ経由で使う方式が Anthropic の利用規約上許容されるか。ZeroClaw はログイン情報を保存・中継しないが、規約の最終判断は本家とユーザーに属する。(2) `ChatResponse.usage` が空（既定の `chat` が捨てる）。
- AI 支援: 本家の規約（FND-005 / RFC #5615）は、AI の出力は提出者の責任で、署名フッターは付けない。AI 署名は入れていない。AI 支援の明記は任意（テンプレートに欄なし）。
- 検証: fmt・clippy・テストの結果は下の「How I tested」。実機（本物の `claude`）は本文に書いた範囲のみ。
- 規模: 約 2,250 行追加（claude_cli.rs 約 1,170 行、protocol.rs 約 730 行、テスト・ドキュメント含む）。1 PR としては大きい。分割するなら protocol.rs（純粋関数）を先に出す案があるが、本家の AGENTS.md の 1 PR 1 関心事の範囲では 1 つの提供元の追加なので 1 本にした。
-->

**Title:** `feat(providers): add claude_cli provider over Claude Code stream-json`

## Summary

- **Base branch:** `master`
- **What changed and why:**
  - New model-provider slot `claude_cli` (alias `claude-cli`) that runs the official `claude` binary per request in headless stream-json mode (`claude -p --input-format stream-json --output-format stream-json --verbose`) under the operator's own Claude Code login. ZeroClaw never stores, reads or forwards Claude credentials; the alias rejects `api_key`, and `ANTHROPIC_*` / `CLAUDE_*` / `CLAUDECODE` are rejected in `env_passthrough`.
  - Fixed lock-down: `--tools ""`, `--permission-mode dontAsk`, `--setting-sources ""`, `--strict-mcp-config`, `--no-session-persistence`, `--system-prompt <ZeroClaw prompt>` (this replaces Claude Code's ~50k-token default prompt). The first `system/init` frame must report no tools, no MCP servers and `dontAsk`, otherwise the request fails closed; a `tool_use` block, a permission denial or an error `result` also fail it.
  - ZeroClaw tools use the existing XML text protocol: the provider overrides only `chat_with_history`, so the default `chat` appends the tool instructions and the agent loop parses `<tool_call>`. Claude Code's own tools stay off.
  - Multi-message history is sent as one user message holding a transcript; framing tags (`<turn`, `</turn`, `<conversation`, `</conversation`) inside untrusted content (tool results, user text) are escaped so they cannot forge a turn boundary.
  - Registered in the config schema, factory, provider list, catalog and `feature-matrix-parity.toml`; documented in `providers/catalog.md`, `providers/configuration.md`, `reference/env-vars.md` and `security/sandboxing.md`.
- **Scope boundary:** No session reuse (one `claude` process per request), no streaming, no image input, temperature is ignored (no matching flag), `ChatResponse.usage` stays empty (the default `chat` drops it; usage is logged at DEBUG). No change to the `anthropic` slot or to the existing `claude-code` alias. No schema version bump (a new optional table, as with `grok_cli`).
- **Blast radius:** The provider enum and slot macro (`for_each_model_provider_slot!`), provider listing, and the shared subprocess runner (via the stacked refactor).
- **Linked issue(s):** Depends on #TBD (`refactor(providers): factor run_bounded_child out of the ACP subprocess runner`). Related #3878 (the old `claude-code` provider lost context between messages; this provider sends the whole history each time).

### What this does, simply

ZeroClaw can already talk to Claude through an API key. This adds a second way: drive the official `claude` command-line tool that the operator has already logged into, so Claude is reachable with a Claude Code subscription and no API key stored in ZeroClaw. Because Claude Code normally brings its own tools, settings and a very large prompt, ZeroClaw starts it with everything turned off and gives it ZeroClaw's own prompt; ZeroClaw's tools, approvals and records keep working exactly as with other providers. Each request starts and ends its own `claude` process, so nothing runs while idle.

## Testing (required)

### How you can test (when useful)

- **Reviewer testing requested?** Yes (needs a logged-in `claude`; skip if unavailable, the unit tests use a fake `claude`).
- **Interface(s) exercised:** `cli` (`zeroclaw agent`).
- **Setup / preconditions:** `claude` installed and logged in; an empty directory for `working_directory`; config:

  ```toml
  [providers.models.claude_cli.default]
  model = "sonnet"
  context_window = 200000
  working_directory = "/absolute/path/to/an/empty/dir"

  [agents.main]
  model_provider = "claude_cli.default"
  ```

- **Steps to run:** `zeroclaw agent -a main -m "Reply with exactly: PONG"`. Then a task that needs two tools (for example, find a markdown file with `glob_search`, then `file_read` it).
- **Expected on this branch (after):** `PONG`; the second task completes through `<tool_call>` / `<tool_result>` rounds.
- **Prior behavior on `master` (before):** `claude_cli` is an unknown provider.

### How I tested

On macOS, Claude Code 2.1.311:

```sh
cargo fmt --all -- --check                      # exit 0
cargo clippy -p zeroclaw-providers -p zeroclaw-config -p zeroclaw-api --all-targets -- -D warnings -A clippy::nonminimal_bool   # exit 0
cargo test -p zeroclaw-providers -p zeroclaw-config -p zeroclaw-api
# zeroclaw-providers lib: test result: ok. 2333 passed; 0 failed; 6 ignored (41 claude_cli tests + 1 ignored live test)
# zeroclaw-config lib:    test result: ok. 2101 passed; 0 failed
# zeroclaw-api lib:       test result: ok. 347 passed; 0 failed
# all other test targets in the three crates: ok, 0 failed
```

- **CI checks relied on and why they cover this change:** the workspace Rust matrix and the docs gates cover the crates and Markdown touched.
- **Known CI coverage gap, if any:** The real `claude` is not available in CI. The unit and fake-`claude` tests cover protocol parsing, lock-down checks, bounds, history framing, cancellation and process-group cleanup; a live test is `#[ignore]`d. Windows was not built locally (the child handling shares the existing ACP code path).
- `-A clippy::nonminimal_bool` is needed locally only because of an existing warning in `zeroclaw-infra/src/acp_session_store.rs` under clippy 1.96.0; this branch does not touch that file.
- **Beyond CI, what did you manually verify?** With the real `claude`: a one-line reply (`PONG`, about 1.5 s, peak RSS about 230 MB including `claude`); a two-tool read task through `glob_search` then `file_read` (correct answer, 3 requests); five parallel `file_read` calls in one reply (all executed, sum correct) with a file that embeds a fake `<tool_call>` and fake closing frame tags, which was not executed; a six-turn conversation with ~90 KB tool results; `skill_creation` and `skill_improvement` working through this provider. Not verified live: very large single-line inputs (tested only through the fake `claude`, ~720 KB), Linux, Windows, and any `claude` version other than 2.1.311.
- **Visual interface evidence:** N/A (no user-visible UI state; CLI text only).
- **If any command was intentionally skipped, why:** full workspace `cargo test` was not run. Locally `zeroclaw-runtime` has two failing relay tests (`relay::local_dial_tests::...`) on macOS 27 that also fail on a checkout without this change.

## Security & Privacy Impact (required)

- New permissions, capabilities, or file system access scope? Yes. It spawns the operator's `claude` binary. Mitigation: fixed argv, cleared environment with an allowlist, a dedicated required working directory, built-in tools and MCP disabled and verified from the `system/init` frame, permission requests denied, bounded frames/stdout/text, process-group kill on every exit path.
- New external network calls? Yes, indirectly: `claude` talks to Anthropic under the operator's own login. ZeroClaw itself opens no new connection.
- Secrets / tokens / credentials handling changed? No. ZeroClaw does not read, store or forward Claude credentials; `api_key` and `ANTHROPIC_*`/`CLAUDE_*` passthrough are rejected.
- PII, real identities, or personal data in diff, tests, fixtures, or docs? No. Test fixtures are synthetic frames.
- Prompt injection or untrusted model-visible text introduced/changed? Yes. Tool results and user text are embedded in a transcript sent as one user message. Mitigation: only the framing tags are escaped, so untrusted content cannot close a turn or the conversation; tool-call markup is deliberately untouched because the loop must parse it.
- If any `Yes`, describe the risk and mitigation: see above. The system prompt is passed as an argument (visible in the local process list, up to 120,000 bytes; larger prompts fail before spawning).

## Compatibility (required)

- Backward compatible? Yes
- Config / env / CLI surface changed? Yes: new optional table `[providers.models.claude_cli.<alias>]`, listed by `zeroclaw providers`. No schema version change; existing configs are unaffected.
- Rust/MSRV/toolchain floor changed? No
- Upgrade steps: none for existing users.

## Rollback

Medium risk (new provider and subprocess).

- **Fast rollback command/path:** `git revert <sha>`; or, without a code change, stop using the alias.
- **Feature flags or config toggles:** None; the provider is inert unless a `claude_cli` alias is configured and selected by an agent.
- **Observable failure symptoms:** requests failing with `claude_cli ...` errors (fixed text, no child output), or a `system/init` lock-down mismatch error.

## Questions for maintainers

- Whether using the operator's own, unmodified `claude` binary this way is acceptable with respect to Anthropic's current terms is for the maintainers and operators to judge; ZeroClaw only launches the official CLI under the user's login and neither stores nor relays credentials.
- Session reuse (a long-lived `claude`) would save about 0.7 s per request in my measurements but keeps an idle process (about 0.18 s CPU per 10 s) resident, so it is left out here.
