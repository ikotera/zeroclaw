<!-- 日本語要約（PR 本文には含めない）
- ブランチ: refactor/acp-cli-run-bounded-child（commit 1 つ、acp_cli/process.rs のみ。実装は 253cfb4d7 の同ファイルの変更を切り出したもの）
- 内容: ACP の子プロセス実行（起動・パイプ・プロセスグループの後始末・期限・stderr の排出）を、プロトコルに依存しない `run_bounded_child` に切り出し、ACP 側はその薄い包みにする。挙動は変えない。
- なぜ別 PR か: 本家は 1 PR 1 関心事。claude_cli の PR（feat/providers-claude-cli）がこれを使うので、先にこれを入れてもらい、feat 側は `Depends on #<この PR>` と書く（stacked）。本家が「提供元と同時でよい」と言えば feat に畳める。
- 関連 issue: なし（新規 issue は不要と判断。リファクタのみ）。
- 利用者へ: この PR は単独では利用者に見える変更がない。本家が嫌がるなら、feat に含めて出す選択もある。
-->

**Title:** `refactor(providers): factor run_bounded_child out of the ACP subprocess runner`

## Summary

- **Base branch:** `master`
- **What changed and why:**
  - Split the protocol-independent part of `run_oneshot_subprocess` (spawn, stdio piping, process-group containment, deadline, kill-and-reap, stderr drain) into `run_bounded_child`, which takes the protocol exchange as a closure over the child's stdin/stdout.
  - `run_oneshot_subprocess` becomes a thin ACP wrapper: it runs the ACP prompt inside the closure, keeps the stdin shutdown handshake, and maps the new `ChildError` back to the existing `AcpSubprocessError`.
  - Purpose: a non-ACP subprocess provider can reuse the same containment instead of copying it (the stacked `claude_cli` PR is the first user).
- **Scope boundary:** No behavior change for ACP. Public items are unchanged; the new items are `pub(crate)`.
- **Blast radius:** `acp_cli` providers (`grok_cli`, `antigravity_cli`, ACP agents) share this runner.
- **Linked issue(s):** None. Stacked PR #TBD (`feat(providers): add claude_cli provider over Claude Code stream-json`) depends on this.

### What this does, simply

The ACP provider runner mixes two jobs: keeping a child process safe (kill the whole process tree on timeout, success, failure or cancellation; bound stderr) and speaking ACP over its pipes. This change separates the two so the safety part can be reused by other providers that talk to a CLI over stdin/stdout. Nothing changes for existing users.

## Testing (required)

### How you can test (when useful)

- **Reviewer testing requested?** N/A, pure refactor covered by the existing ACP subprocess tests.

### How I tested

```sh
cargo fmt --all -- --check                      # exit 0
cargo clippy -p zeroclaw-providers --all-targets -- -D warnings -A clippy::nonminimal_bool   # exit 0
cargo test -p zeroclaw-providers --lib acp
# test result: ok. 40 passed; 0 failed; 5 ignored; 0 measured; 2252 filtered out
```

- **CI checks relied on and why they cover this change:** the workspace Rust matrix covers `zeroclaw-providers`.
- **Known CI coverage gap, if any:** The process-tree cleanup tests are Unix-focused; I did not build for Windows (the structure keeps the existing `cfg(windows)` handling unchanged).
- `-A clippy::nonminimal_bool` is needed locally only because of an existing warning in `zeroclaw-infra/src/acp_session_store.rs` under clippy 1.96.0; this branch does not touch that file.
- **Visual interface evidence:** N/A.

## Security & Privacy Impact (required)

- New permissions, capabilities, or file system access scope? No
- New external network calls? No
- Secrets / tokens / credentials handling changed? No
- PII, real identities, or personal data in diff, tests, fixtures, or docs? No
- Prompt injection or untrusted model-visible text introduced/changed? No

## Compatibility (required)

- Backward compatible? Yes
- Config / env / CLI surface changed? No
- Rust/MSRV/toolchain floor changed? No

## Rollback

Low risk: `git revert <sha>`.
