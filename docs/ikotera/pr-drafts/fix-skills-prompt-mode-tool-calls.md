<!-- 日本語要約（PR 本文には含めない）
- ブランチ: fix/skills-prompt-mode-tool-calls（commit 1 つ、creator.rs のみ）
- 内容: プロンプト方式（XML）の提供元では、モデルが `<invoke>` 形式で道具を呼ぶと、スキル自動作成の履歴抽出が 0 件と数え、「道具 2 回以上」の条件を満たさず、ログも出ないまま作られない。実行側と同じパーサを先に使うよう直す。
- 関連 issue: 修正対象そのものの issue は見つからなかった（#12655 は別原因で修正済み・#12845 で merge 済み。#11332 は経路の違う別の不具合）。本文は `Related #12655`、`Related #11332`（触れない旨）にしている。issue を先に立てるかは利用者が決める。
- AI 支援の扱い: 本家の規約（AGENTS.md、how-to.md、FND-005 / RFC #5615）は、AI 署名フッターや `Co-authored-by` を付けず、人間の提出者が内容の正確さと review 対応に責任を持つ、という形。本文に AI の署名は入れていない。AI 支援を明記する義務は PR テンプレートに無い。明記するかは利用者が判断する（本文の末尾の注記は任意）。
- 出す前の確認: 本文の「How I tested」の出力は macOS・ローカルの実測。CI の結果は PR 後に確認が要る。
-->

**Title:** `fix(skills): count prompt-mode tool calls when extracting history for skill creation`

## Summary

- **Base branch:** `master`
- **What changed and why:**
  - `extract_tool_calls_from_history` now runs the agent loop's own parser (`zeroclaw_tool_call_parser::parse_tool_calls`) on each stored assistant reply first, and only falls back to the old hand-written `<tag>{json}</tag>` scan when the parser finds nothing.
  - In prompt (XML) mode the assistant reply is stored verbatim. The loop executes `<tool_call>{json}</tool_call>` and Anthropic-style `<invoke name=..><parameter ..>` spellings, but the old scan counted `<invoke>` calls as zero and a `<tool_call>` as one call named `tool_call`. A two-call task could therefore stay below the `>= 2` creation threshold, and no log line says why.
- **Scope boundary:** Only the history extraction used by post-turn skill creation. The creation threshold, the reflection prompt, slug generation, and the skill review path are unchanged.
- **Blast radius:** Skill creation for providers that use the prompt (XML) tool protocol. Native tool-call history is handled by the earlier branches of the same function and is not touched.
- **Linked issue(s):** Related #12655 (earlier fix to native-history extraction in the same function), Related #11332 (separate: CLI-only hooks)

### What this does, simply

Skill auto-creation looks back over a finished turn and asks "did the agent use at least two tools?". With providers that call tools through XML text instead of native tool calls, that look-back only recognised one spelling of the XML. When the model happened to use the other spelling (which the agent loop executes fine), the tool calls were not counted, so no skill was created and nothing was logged. This change makes the look-back recognise every spelling the loop itself accepts, so a task that really used two tools is counted as such.

## Testing (required)

### How you can test (when useful)

- **Reviewer testing requested?** N/A. The regression is covered by a deterministic unit test built from replies recorded in a live run; reproducing it live depends on the model's choice of tool-call spelling.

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
- New test `extracts_invoke_and_tool_call_spellings_the_loop_executed` uses two assistant replies recorded from a live prompt-mode run (first reply in `<invoke>` spelling with a stray U+FFFD and a made-up `<tool_result>`, second in `<tool_call>` JSON spelling). Before the change it fails with one record (`name: "tool_call"`), so `calls.len() >= 2` is false; after, both calls are counted with their real tool names and arguments.
- `-A clippy::nonminimal_bool` is needed locally only because of an existing warning in `zeroclaw-infra/src/acp_session_store.rs` under clippy 1.96.0; this branch does not touch that file.
- **Beyond CI, what did you manually verify?** In a live run with a prompt-mode provider, a two-tool task whose first reply used the `<invoke>` spelling created no skill and logged nothing (the loop had executed both calls); with a prompt-mode provider after this change, two-tool tasks created a skill (`Auto-created skill from execution`). The failing live turn itself could not be reproduced on demand because the spelling is the model's choice, so the unit test above is the regression evidence. I did not test native tool-call providers live.
- **Visual interface evidence:** N/A (no user-visible interface).
- **If any command was intentionally skipped, why:** full workspace `cargo test` was not run; the changed module's tests were.

## Security & Privacy Impact (required)

- New permissions, capabilities, or file system access scope? No
- New external network calls? No
- Secrets / tokens / credentials handling changed? No
- PII, real identities, or personal data in diff, tests, fixtures, or docs? No
- Prompt injection or untrusted model-visible text introduced/changed? No. The parser runs on stored assistant text that the loop already parsed; the recorded `ToolCallRecord`s feed the same reflection step as before.

## Compatibility (required)

- Backward compatible? Yes
- Config / env / CLI surface changed? No
- Rust/MSRV/toolchain floor changed? No

## Rollback

Low risk: `git revert <sha>`.
