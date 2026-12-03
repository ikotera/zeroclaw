<!-- 日本語要約（PR 本文には含めない）
- ブランチ: fix/skills-review-prompt-mode-trigger（commit 1 つ、review.rs のみ。fmt 修正を含む）
- 内容: スキルの自動改善（見直し）の発火条件 `count_tool_iterations` が `role == "tool"` だけを数えるため、プロンプト方式の提供元（道具結果が `[Tool results]` で始まる user メッセージで入る）では常に 0 で、見直しが一度も走らない。その user メッセージも数えるようにする。
- 関連 issue: 該当する既存 issue は見つからなかった。#11332（経路の違う別の不具合）を Related に。issue を先に立てるかは利用者が判断。
- 前の PR（creator.rs）とは別ファイル・別の関心事なので分けた。依存はない（どちらを先に入れてもよい）。
- AI 支援の扱いは fix-skills-prompt-mode-tool-calls.md の日本語要約を参照。AI 署名は入れていない。
-->

**Title:** `fix(skills): trigger skill review for prompt-mode tool rounds`

## Summary

- **Base branch:** `master`
- **What changed and why:**
  - `count_tool_iterations` (used by `should_trigger` for the background skill review) counted only `role == "tool"` messages. Providers that use the prompt (XML) tool protocol have no tool role: each round of tool results comes back as one `user` message that starts with the `[Tool results]` carrier prefix (`zeroclaw_api::tool_carrier::is_prompt_tool_carrier`).
  - Count those carrier messages too, so the review can reach `nudge_interval_iterations` for such providers. One round counts as one iteration (native providers count one per call, so a round of parallel calls is under-counted for prompt-mode; this errs on the side of reviewing later, not earlier).
- **Scope boundary:** Only the iteration count that gates the review. The cooldown, the review prompt, the review tools, and `summarize_actions` are unchanged.
- **Blast radius:** Skill review for prompt-mode providers. Native-tool providers are unaffected (their history has no carrier messages).
- **Linked issue(s):** Related #11332 (separate: review and creation hooks do not run for channel/gateway turns)

### What this does, simply

After a long tool-heavy turn, ZeroClaw can run a background "skill review" that updates a saved skill. It only starts once the turn has used enough tool rounds, and it counted rounds by looking for messages with the `tool` role. Providers that call tools through XML text deliver results inside an ordinary user message instead, so the count stayed at zero and the review never started (the log shows `Skill review: iteration budget not reached, skipping {iters: 0, threshold: 10}`). This change counts those messages as tool rounds.

## Testing (required)

### How you can test (when useful)

- **Reviewer testing requested?** N/A. The unit test builds the exact history shape a prompt-mode provider produces.

### How I tested

On macOS, at this branch:

```sh
cargo fmt --all -- --check                      # exit 0
cargo clippy -p zeroclaw-runtime --all-targets -- -D warnings -A clippy::nonminimal_bool   # exit 0
cargo test -p zeroclaw-runtime --lib skills::
# test result: ok. 285 passed; 0 failed; 0 ignored; 0 measured; 6178 filtered out
```

- **CI checks relied on and why they cover this change:** the workspace Rust matrix covers `zeroclaw-runtime`.
- **Known CI coverage gap, if any:** None known.
- New test `count_tool_iterations_counts_prompt_mode_tool_result_carriers`: a history with two carrier messages and one plain user message gives a count of 2, `should_trigger(.., 2)` is true and `should_trigger(.., 3)` is false.
- `-A clippy::nonminimal_bool` is needed locally only because of an existing warning in `zeroclaw-infra/src/acp_session_store.rs` under clippy 1.96.0; this branch does not touch that file.
- **Beyond CI, what did you manually verify?** With a prompt-mode provider and `nudge_interval_iterations = 1`, a two-tool turn started the review fork, which read the skill and applied a `skill_manage patch` that rewrote `SKILL.md`. Before the change, the same setup logged `iters: 0` and never started the review. I did not test native tool-call providers live, and checked only the CLI path (`zeroclaw agent -m`).
- **Visual interface evidence:** N/A (no user-visible interface).
- **If any command was intentionally skipped, why:** full workspace `cargo test` was not run; the changed module's tests were.

## Security & Privacy Impact (required)

- New permissions, capabilities, or file system access scope? No
- New external network calls? No
- Secrets / tokens / credentials handling changed? No
- PII, real identities, or personal data in diff, tests, fixtures, or docs? No
- Prompt injection or untrusted model-visible text introduced/changed? No. A user message that merely starts with the carrier prefix would now count as a round; this only affects when an already-opt-in review may start.

## Compatibility (required)

- Backward compatible? Yes
- Config / env / CLI surface changed? No
- Rust/MSRV/toolchain floor changed? No

## Rollback

Low risk: `git revert <sha>`. To stop reviews without reverting, set `[skills.skill_improvement] enabled = false`.
