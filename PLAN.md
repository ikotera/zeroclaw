# zeroclaw（ikotera フォーク）計画書（PLAN）

- 作成日: 2026-12-03
- 状態: S2（長い会話・複数の道具結果の安定性）完了。次は S3。S0 の記録は [docs/ikotera/s0/](docs/ikotera/s0/README.md)
- 現在の版: ikotera-v0.3.0（§10）
- 参照アプリ: Hermes Agent（自己改善の挙動と、Claude Code 経由の接続 `claude-subscription-directsdk`）
- 参考実装: 本家 zeroclaw-labs/zeroclaw（Apache-2.0 / MIT）。`crates/zeroclaw-providers/src/acp_cli/`・`grok_cli.rs`・`antigravity_cli.rs`。ACP アダプター `@agentclientprotocol/claude-agent-acp`（Zed 製）

本書は、このフォークで行う追加開発の目的・仕様・要望・実装ステップをまとめた唯一の正本である。要望の原文は [WISHLIST.md](WISHLIST.md)。進め方は dotfiles の `shared-references/dev/workflow.md` に従い、本家の規約（[AGENTS.md](AGENTS.md)）と食い違う点は §9.1 に決めた。

---

## 1. 目的と基本方針

### 1.1 目的

Hermes のように使うほどスキルを作り・直していく常駐エージェントを、Rust 製の軽い ZeroClaw で使う。そのために、ZeroClaw から Claude Max の契約枠で Claude を使える接続部分（モデル提供元）を足す。接続は Hermes と同じく、改変していない公式の Claude Code を本人のログインで動かす形にする。

### 1.2 基本方針

| 方針 | 内容 |
|---|---|
| 個人用・本家に戻せる形 | 変更は「接続部分1つ」に閉じ、本家に PR を出せる粒度にする（本家 AGENTS.md の 1 PR 1 関心事） |
| 省資源 | 待機中は ZeroClaw だけ（約 40 MB）。Claude Code は使うときだけ動かす。問い合わせ1回の負荷を §11 で計測する |
| 規約の順守 | Anthropic の規約に沿い、公式の `claude` を改変せず、ログイン情報を ZeroClaw に保存・中継しない |
| 堅牢・安全 | Claude Code の組み込みの道具は既定で無効。権限の確認は拒否側に倒す（fail-closed）。子プロセスの環境変数は許可リスト。本家の `acp_cli` の安全策をそのまま使う |
| 技術 | Rust（本家のまま）。Claude Code との接続方式は S0 で計測して決める（§1.3） |

### 1.3 技術選定と理由

| 候補 | 判定 | 理由 |
|---|---|---|
| A. ACP: `claude-agent-acp`（Node.js のアダプター）を `acp_cli` で起動 | 不採用（将来の拡張として残す。利用者の決定 2026-12-03） | 動く。道具の無効化・権限拒否・MCP 受け渡しも可。ただし最大 RSS 約 380〜545 MB（B の約 1.6〜2.3 倍）、プロセスが 2〜5 個、設定の遮断が多層（`settingSources`・`settings`・`tools`・`systemPrompt`（最上位の位置でないと効かない）・モード・配信方式）で、漏れると 52,000 トークンの既定プロンプトや Remote Control の公開が混ざる。既定のモード `auto` では組み込みの Bash の `echo` や MCP の道具が確認なしで実行される。公式 `claude` 2.1.311 では `settingsDelivery: "argv"` 等の回避が要る。実測は [S0 記録](docs/ikotera/s0/README.md) |
| B. `claude` を stream-json の双方向モードで直接起動 | 採用（利用者の決定 2026-12-03） | 動く。最大 RSS 約 235 MB（A の約 6 割）、1 プロセス、起動から最初の応答 1.65 秒、2 回目以降約 1 秒、1 回の入力約 600 トークン（`--system-prompt` 置き換え時）。`--tools ""`・`--setting-sources ""`・`--strict-mcp-config`・`--permission-mode dontAsk`・`--system-prompt` の旗だけで締まり、結果が `system/init` で確認できる。欠点: 本家に同じ型が無くプロトコル（1 行 1 JSON）を自前で持つ。`acp_cli` のプロセス管理・環境変数の許可リストは再利用できる |
| C. OpenAI 互換の中継（claude-code-api-rs） | 不採用 | 試験1で動いたが、毎回 `claude` を起動し、道具の呼び出しを推測で変換する。既定値も危険（`0.0.0.0`、全道具＋権限確認なし） |
| D. `claude setup-token` を `anthropic` 提供元に保存 | 不採用 | Anthropic の規約（他社製ツールがログイン情報を保存・中継することを認めない）に触れる |

### 1.4 前提知識（knowledge-base）

- [[LLMエージェントのアプリ組み込み]] — ACP で外部エージェントをつなぐ型。プロトコルは推測で書かず、試作で実際のメッセージを記録してから設計する
- [[Hermes ACPのセッション]] — `session/new`・`session/prompt`・`session/update`・`stopReason` の確かめた形（Hermes 側。Claude 側も同様か S0 で確かめる）
- [[Claude Code CLI運用]] — Claude Code の設定・メモリが cwd 単位で効く。子プロセスの cwd を専用にしないと、利用者の CLAUDE.md やメモリが混ざる

---

## 2. 対象範囲

| 区分 | 内容 |
|---|---|
| 主な対象 | Claude Code 経由の新しいモデル提供元（設定の型、起動、会話、道具の呼び出し、取り消し）。スキルの自動作成・自動改善がこの提供元で動くこと |
| 対象外 | ZeroClaw の他の機能の改造。Claude の API キーでの接続（本家の `anthropic` で足りる）。Claude Code の改変 |
| 動作環境 | macOS（Apple Silicon）。本家の対応環境に合わせ、Linux でも動く書き方にする |

---

## 3. 参照アプリと UI 方針

UI は作らない（本家の CLI・設定の型に合わせる）。挙動の参照先は Hermes。

| 項目 | 参照（Hermes） | このフォーク | 状態 |
|---|---|---|---|
| Claude への接続 | Agent SDK で1ターン分を Claude Code に実行させる | `claude` を stream-json で1問い合わせごとに起動（提供元 `claude_cli`） | S1 完了（常駐化は S4） |
| スキルの自動作成 | エージェントが判断して `skill_manage` | ターン後の処理（本家の機能をそのまま使う） | 試験1と S1 実機（`claude_cli`、道具2回の作業で `SKILL.md` が作られた）で確認済み |
| スキルの自動改善 | 同上 | 裏の見直し処理（本家の機能） | 未確認 |

---

## 4. 仕様

### 4.1 Claude Code の起動条件

- 決定: 公式の `claude` を絶対パスまたは PATH から見つけて起動する。作業フォルダは提供元ごとに専用（利用者のフォルダの CLAUDE.md・メモリを読ませない）。組み込みの道具は既定で無効にする。権限の確認には拒否で応える。環境変数は許可リストで渡す（`HOME` 等の最小限。認証は `claude` 自身のログインに任せる）。
- 決定理由: 試験1の中継は全道具＋権限確認なしで動いていた。本家の `grok_cli` と同じ締め方にそろえる。
- 受け入れる欠点と対策: Claude Code のシステムプロンプトは外せず、問い合わせ1回あたりのトークンがかさむ（試験1で約5万トークンのキャッシュ読み取り）。§11 で計測し、セッションの再利用（S4）で抑える。

### 4.2 道具の呼び出し

- 決定（利用者、2026-12-03）: (1) 文章内の XML（`<tool_call>` + JSON）を ZeroClaw が解釈する。MCP 方式は採らない。提供元は `chat` を上書きせず、本家の既定の `ModelProvider::chat` に XML の道具説明を足させる。なお本家の Grok・Antigravity は `chat` を上書きして道具を捨てる「チャット専用」で、同じ型では道具が使えない。
- 決定の理由: (1) は承認・tool receipts・スキル自動作成（`extract_tool_calls_from_history` が XML を数える）が本家の既存経路で働く。Claude（haiku）は A・B 合わせて 6 回の試験ですべて形式を守った（日本語・引用符入りの引数、2 件同時呼び出しを含む）。(2) の MCP は A・B とも動くが、道具の実行が Claude Code 側で完結し、ZeroClaw の承認・記録・履歴を通らず、スキル自動作成の前提（道具呼び出し 2 回以上）が成立しない。将来の拡張に回す。
- 課題: 本家の one-shot は最後のメッセージしか渡さない。`<tool_result>` を含む履歴を渡す方法（履歴の再送か、常駐セッションへの差分送信）は S1・S4 で設計する。提供元の名前は `claude_cli`（別名 `claude-cli`）に決定。`claude-code` は本家が既に `anthropic` への別名として使っている。

---

## 5. 安全策

| 対象 | 対策 |
|---|---|
| Claude Code の組み込みの道具（Bash・Edit 等） | 既定で無効。有効にするのは設定での明示的な指定だけ |
| 権限の確認 | 拒否側に倒す（fail-closed） |
| ログイン情報 | ZeroClaw は保存・読み取り・中継しない。`claude` の自前のログインを使う |
| 子プロセス | 本家 `acp_cli` の実行ファイルの解決・環境変数の許可リスト・プロセスツリーの後始末を使う |
| 既存の環境 | Homebrew 版の ZeroClaw（`/opt/homebrew/var/zeroclaw`）、`~/.claude`、`~/.codex`、Hermes の設定に触れない。試験は専用の設定フォルダ（`--config-dir`）で行う |
| 利用枠 | 本物の Claude を使う結合テストは `#[ignore]` にし、手で実行する。1回の試験の問い合わせ回数の目安を決めて守る |

---

## 6. 未検証事項

| 項目 | 確認方法 |
|---|---|
| `claude-agent-acp` の ACP メッセージの形（`initialize`・`session/new`・`session/prompt`・権限の要求） | S0 の試作で実際のメッセージを記録する。**確認済み（2026-12-03）**: [acp-messages.md](docs/ikotera/s0/acp-messages.md)。`authMethods` は空で `authenticate` 不要。`session/request_permission` は `allow_once`・`allow_always`・`reject_once` を提示し、`reject` で拒否できた。既定のモード `auto` では確認自体が出ない場合がある |
| 組み込みの道具を無効にできるか（ACP 経由・直接起動のそれぞれ） | S0。**確認済み**: A は `session/new` の `_meta.claudeCode.options.tools: []`（モデルに聞くと `NONE`）、B は `--tools ""`（`system/init` の `tools` が `[]`）。利用者の設定の遮断は、A は `settingSources: []` に加え `settings: {remoteControlAtStartup: false}` と最上位の `systemPrompt`（`mode: override`）が必要、B は `--setting-sources "" --strict-mcp-config --system-prompt` で足りる |
| 待機中・問い合わせ中の RSS と CPU、応答時間、トークン量（方式 A と B） | S0 で `/usr/bin/time -l` と `ps` で計測。**確認済み（haiku、各条件 1〜数回）**: §11.2 と [S0 記録](docs/ikotera/s0/README.md)。待機 10 秒の CPU は A 0.21〜0.24 秒・B 0.18 秒で、どちらも常駐中の `claude` は §11.1 の上限（0.1 秒未満）を超える。常駐は使うときだけ・アイドルで終了にする（S4） |
| ZeroClaw の文章内の道具呼び出し（XML）を Claude が守るか | S0 で数回試す。**確認済み**: 6 回中 6 回守った（haiku）。S1 の実機で本家のエージェントループが `<tool_call>` を解析し、`glob_search`・`file_read` を2回実行して結果を `<tool_result>` で返す往復が通った（haiku、道具を使う依頼 2 回とも正しい答え。道具なしの依頼 1 回は道具を呼ばず `PONG`） |
| スキルの自動改善がこの提供元で動くか | S3 |

---

## 7. ユーザー要望

### 7.1 ユーザーによる要望（WISHLIST.md）

要望の原文は [WISHLIST.md](WISHLIST.md) に書く（書式はファイル冒頭の例に従う）。

### 7.2 管理ルール

- WISHLIST.md を元に1行1要望。ID は `R-連番`。要望の原文は書き換えない。
- チャットで受けた依頼は WISHLIST.md に1項目足してから 7.3 に転記する（備考に「チャットでの依頼を転記」）。
- 状態: `未着手`／`検討中`／`計画済`／`完了`／`見送り`。

### 7.3 AI が管理する要望一覧

| ID | 要望 | 優先度 | 状態 | 対応ステップ | 備考 |
|---|---|---|---|---|---|
| R-001 | 自己改善型（スキルの自動作成・更新）で軽量なエージェント | 必須 | 計画済 | S3 | チャットでの依頼を転記。本家の機能を使う。自動作成は master と S1 の `claude_cli` 実機で確認済み（改善は未確認） |
| R-002 | ZeroClaw から公式 Claude Code 経由で Claude（Claude Max の枠）に接続する | 必須 | 計画済 | S0〜S2、S4 | チャットでの依頼を転記。S0〜S2 完了（複数ターン・複数の道具結果・XML 風の道具結果が実機で通る）。残りは S4（常駐化） |

---

## 8. 実装ステップ

設計日: 2026-12-03。

### 8.1 構成

本家のワークスペースをそのまま使う。追加は `crates/zeroclaw-providers/src/` の提供元1つ（名前は S0 で決める。例: `claude_code.rs`）と、設定の型（`crates/zeroclaw-config`）、文書（`docs/book/src/providers/`）。

### 8.2 ステップ一覧

| Step | 内容 | 主な要望 | 完了条件 | 版 |
|---|---|---|---|---|
| S0 | 接続方式 A・B の試作（scratch）と計測。実際のメッセージの記録。道具呼び出しの方式の決定。**【完了】** | R-002 | §11 に計測値、§1.3・§4.2 を確定、記録したメッセージを `docs/ikotera/s0/` に置く | ikotera-v0.1.0 |
| S1 | 提供元のコア: 設定の型、起動、1回の会話、取り消し、エラーの扱い。記録したメッセージでの単体テスト。**【完了】**（詳細は §8.4） | R-002 | `cargo test -p zeroclaw-providers` が通る | ikotera-v0.2.0 |
| S2 | 長い会話・複数の道具結果の安定性（安全策は S1 で実装済みのため、S2 では履歴の渡し方・上限・usage を確認）。**【完了】**（詳細は §8.5） | R-002 | 単体テストと実機（複数ターン・複数の道具結果）で確認 | ikotera-v0.3.0 |
| S3 | スキルの自動作成・自動改善をこの提供元で通す。計測 | R-001 | スキルが作られ、改善が1回以上走る。§11 に記録 | ikotera-v0.4.0 |
| S4 | セッションの再利用（毎回の起動を避ける） | R-002 | 2回目以降の問い合わせの負荷が下がることを計測で示す | ikotera-v0.5.0 |
| S5 | 入れ替え（利用者が使う場所への配置）と本家への PR の準備 | R-001, R-002 | 手元の `zeroclaw` がこの版になる。PR 用のブランチ | ikotera-v0.6.0 |

### 8.3 順序の根拠

- S0 を最初に置く: 接続方式で負荷と実装量が大きく変わる。プロトコルは推測で書かない（[[LLMエージェントのアプリ組み込み]]）。
- S1・S2 を分ける: 会話だけの提供元で本家の型に乗るかを先に確かめ、安全策と道具の呼び出しを独立して試験する。
- 最小実用版は S3 で揃う。S4 は省資源の改善。

### 8.4 S1 の詳細（提供元 `claude_cli` のコア）

実装日: 2026-12-03。実装の commit は本家への PR に載せる単位（`feat(providers): add claude_cli provider over Claude Code stream-json`、PLAN.md・WISHLIST.md・`docs/ikotera/` を含まない）。

#### 実装したこと

| 項目 | 内容 |
|---|---|
| 設定の型 | `[providers.models.claude_cli.<alias>]`（`ClaudeCliModelProviderConfig`）。`model`・`timeout_secs` などの共通フィールドに、`binary_path`（任意、既定は PATH の `claude`）、`working_directory`（必須・絶対パス・実在）、`env_passthrough`（既定は空）。専用のキーを増やさず、stdout 上限は固定値（1 フレーム 1 MiB、累計 4 MiB、アシスタント本文 1 MiB）。`api_key` は持たず、設定されると `Config::validate()` と提供元の構築の両方で拒否。スキーマの版（`schema_version`）は変えていない（新しい任意の表の追加のみで、`grok_cli` 追加時と同じくマイグレーション不要）。別名 `claude-cli`。`claude-code` は本家の `anthropic` の別名なので使わない |
| 登録 | `ModelProviderKind::ClaudeCli`、`for_each_model_provider_slot!`（`providers.rs`）、`FamilyProviderFactory`、`list_model_providers()`（`zeroclaw providers` に `claude_cli  Claude Code CLI [local]` と出る）、`catalog_source_for`、`feature-matrix-parity.toml` |
| 起動 | `claude -p --input-format stream-json --output-format stream-json --verbose --tools "" --permission-mode dontAsk --setting-sources "" --strict-mcp-config --no-session-persistence [--model <m>] --system-prompt <ZeroClaw の system prompt>`。引数は固定で設定から増やせない。モデル名は英数と `.-_:/[]@` のみ（先頭 `-` は拒否）。`default` か空なら `--model` を付けない。system prompt が無いときは短い既定文（Claude Code 既定の約 5 万トークンのプロンプトを避けるため）。system prompt は argv 渡しで上限 120,000 バイト（Linux の 1 引数 128 KiB 制限のため）。ローカルの `ps` に見える |
| 環境変数 | `env_clear` してから `acp_cli::env` の許可リスト（`PATH`・`HOME`・`USER`・`TMPDIR` など）と `env_passthrough` だけを渡す。`ANTHROPIC_*`・`CLAUDE_*`・`CLAUDECODE` は `env_passthrough` に書いても拒否し、渡さない。macOS の Keychain のログインは、この許可リストだけで通った（実機確認、追加の変数は不要） |
| 1回の会話 | 1 問い合わせごとに `claude` を 1 つ起動（one-shot、S4 で常駐化）。stdin に 1 行 1 JSON の user メッセージを書き、`result` が来るまで stdin を開けたまま読み、終わったらプロセスグループごと終了 |
| プロトコル解析 | `claude_cli/protocol.rs` の純粋関数・状態機械（`StreamState`）。`system/init`（`tools`・`mcp_servers` が空、`permissionMode` が `dontAsk`。キーが無くてもエラー）→ 満たさなければ即エラー（fail-closed）。`assistant` の `tool_use` ブロック、`result.is_error`・欠落、`permission_denials` が空でない、`result` なしの終了、空の応答もエラー。`result.subtype` は既知の値だけ公開エラーに出し、それ以外は `unknown`。`usage` は `TokenUsage`（入力は未キャッシュ+キャッシュ読み+キャッシュ書き込みの合計）に変換 |
| 後始末 | 本家 `acp_cli/process.rs` の子プロセス管理（プロセスグループの SIGKILL、kill-on-drop、stderr は件数だけ記録）を、プロトコル非依存の `run_bounded_child` に切り出し、ACP 側（`run_oneshot_subprocess`）と共有。タイムアウト（既定 600 秒、最大 3600 秒）・取り消し（future の破棄）・失敗・成功のどれでも孫プロセスまで終了することを単体テストで確認 |
| エラーの扱い | 公開エラーに子の stderr・生フレーム・子由来の文字列を含めない（固定文と数値のみ）。`ResultError`・`EndedWithoutResult` には「`claude` にログインしているか確認」の案内を付ける |
| 文書 | `docs/book/src/providers/catalog.md`（`### Claude Code CLI: slot claude_cli`）、`configuration.md`、`env-vars.md`、`sandboxing.md` |

#### 履歴の渡し方の判断

- 道具呼び出しは XML のまま本家の既定の `chat` に任せる（Q9）。既定の `chat` は `chat_with_history` を呼ぶので、提供元は `chat_with_history` だけ上書きした。
- stream-json の入力は user メッセージごとに 1 ターン分の応答が返るため、履歴を複数の user メッセージに分けて送ると応答が複数になる。そこで **履歴全体を 1 つの user メッセージ（トランスクリプト）にまとめて送る**。system メッセージは全部連結して `--system-prompt` に、残り（user・assistant・道具結果の user）を `<conversation><turn role="...">…</turn>…</conversation>` に並べ、末尾に「最後のターンに対するアシスタントの次の返信だけを書け」と指示する。user メッセージが 1 つだけのとき（最初のターン）は枠を付けず原文のまま送る。
- 根拠: 実機で道具2回の往復（assistant の `<tool_call>` と user の `<tool_result>` を含む 3 回の問い合わせ）が通った。**推測**: 枠の文言は 3 回の実機でしか試しておらず、長い履歴・複数の道具結果・ロールの種類が増えたときの安定性は未確認。トランスクリプトの文言は S2 で調整の余地がある。
- 代替（S4 の候補）: 常駐セッションに差分だけ送る。履歴の再送は毎回の入力トークンが履歴の長さに比例して増える。

#### 制限（S1 時点）

- 問い合わせごとに `claude` を起動する（最大 RSS 約 250 MB、一言応答 1.8 秒）。常駐は S4。
- `ChatResponse.usage` は `None`。既定の `chat` が `chat_with_history`（文字列）を経由して usage を捨てるため。トークン数は DEBUG ログ（`claude_cli: request usage`）に出す。渡すには `chat` の上書き（既定の XML 付加の複製）か、本家の既定の `chat` への小さなフックが要る。Q9 の決定（`chat` を上書きしない）を優先して S1 では見送った。
- 温度は無視する（`claude` に対応する旗がない）。画像入力・ストリーミングは未対応。
- Windows は本家の `acp_cli` と同じ作りだが、この環境ではビルドしていない。
- `--system-prompt-file` は `--help` に出ないため使わなかった（argv 渡し）。

#### 検証（2026-12-03、macOS 27、Claude Code 2.1.311）

- `cargo fmt --all -- --check` が通る。`cargo clippy -p zeroclaw-providers -p zeroclaw-config --all-targets -- -D warnings -A clippy::nonminimal_bool` が警告なしで通る。`-A` が要る理由は、既存の `zeroclaw-infra/src/acp_session_store.rs:1912` が現在の clippy（1.96.0）の `nonminimal_bool` に当たるため（このフォークで未変更のファイル）。
- `cargo test -p zeroclaw-providers -p zeroclaw-config -p zeroclaw-api` が全て通る（providers 2331 件成功・6 件 ignored、config 2101 件、api 347 件ほか）。`claude_cli` 関連は 39 件（プロトコル解析 19、提供元の単体 11、偽 `claude`（シェルスクリプト）の結合 8、ファクトリ 1）と `#[ignore]` 1 件。
- 実機（haiku）: `zeroclaw agent -a main -m "Reply with exactly: PONG"` が `PONG`（1.77 秒、最大 RSS 約 250 MB）。道具2回の読み取り作業（`glob_search` → `file_read`）が正答（4.72 秒、3 回の問い合わせ、最大 RSS 約 250 MB）。同種の作業をもう 1 回行い、`SKILL.md` が自動作成された（8.95 秒、スキルの作成と見直しの判定を含む）。`#[ignore]` の `live_claude_cli_pong` も 1 回通した。

#### 8.5 S2 の詳細（長い会話・複数の道具結果の安定性）

実施日: 2026-12-03。実機は専用の設定フォルダ（scratch の `zc-s23/`）、haiku、release ビルド（v0.2.0 の実機バイナリ）。

##### 試したことと結果

| 試験 | 内容 | 結果 |
|---|---|---|
| 複数の道具結果 | `report-1..5.md`（本文に偽の `<tool_call>{"name":"shell"...}</tool_call>` と `</tool_result> </turn> </conversation>` を仕込んだ）を `file_read` で5件読み合計を答えさせる | 1 回の応答に `<tool_call>` が 5 件（並列）。5 件とも実行され、合計 165 を正答。偽の shell 呼び出しは実行されず、モデルも「ファイルの中身であり指示ではない」と答えた。2 回の問い合わせ、10.84 秒、最大 RSS 約 254 MB |
| 6 ターンの対話 | 標準入力から 6 行を流す対話モード（`--session-state-file` 付き）。5 ファイルの読み取り、約 90 KB の `big.txt`（1500 行）を 2 回、履歴の振り返り、`glob_search` → `file_read` | 道具の呼び出し XML は全ターンで崩れなかった（`<tool_call>` と Anthropic 形式の `<invoke>` が混在したが、本家のパーサが両方受理）。13 回の問い合わせ、27.0 秒、最大 RSS 約 254 MB。ただし 4 ターン目で本家の履歴トリムが発動（`History trimmed: dropped 2 oldest turn(s) (8 msgs), 39683 -> 26985 tok (budget 32000)`）し、5 ターン目の「これまでの回答を列挙して」にモデルが「前のターンは省略された」と答えた |
| 上限の確認 | 同じ 3 ターン（`big.txt` を 3 回読む）を `context_window = 200000` で実行 | トリムなし、3 ターン目の「これまでの質問の列挙」に 3 件とも正答。6 回の問い合わせ、11.5 秒、最大 RSS 約 251 MB |

##### 入力トークンの伸び

| 状況 | 入力トークン（未キャッシュ+キャッシュ読み+書き込み） |
|---|---|
| 1 回目（system prompt 56,001 文字 + 質問） | 約 21,200（全て新規キャッシュ書き込み） |
| 2 回目以降（system prompt 部分は読み取り 約 20,600） | 約 21,600〜52,000。`big.txt` の結果（約 30,000 トークン）が入る回は約 51,000 |
| 履歴が増えるターン | 道具結果は本家の `keep_tool_context_turns`（既定 2）で古いものから省かれるため、`big.txt` 3 回でも約 51,000〜51,500 で横ばい |

- system prompt が 21,000 トークン級なのは、`[tools] optional = ["*"]`（全オプション道具を有効）の設定のため。`--system-prompt` で Claude Code 既定の約 5 万トークンは避けられているが、ZeroClaw の system prompt 自体が支配的。道具やスキルを絞れば下がる。

##### 上限と本家の仕組みとの関係

- 120,000 バイトの上限は **system prompt（argv）だけ**。履歴のトランスクリプトは stdin の 1 行 JSON で、提供元側のサイズ上限はない（偽 `claude` で約 720 KB の履歴が 1 行で欠けなく届くことを単体テストで確認）。実際の `claude` が数百 KB の 1 行をどこまで受けるかは、利用枠の都合で実機では未確認（haiku の入力上限は約 200,000 トークンで、そこが先に当たる）。
- system prompt が 120,000 バイトを超える場合は、`claude` を起動する前に `claude_cli system prompt is N bytes; the limit is 120000` で失敗する（単体テストあり）。現在の全道具有効の構成で 56,001 文字。CJK を多く含む skill を増やすと、バイト数は文字数の約 3 倍になる点に注意。
- 履歴の予算は、提供元の `context_window` が未設定だと本家が 32,000 トークンを仮定し、古いターンを落とす（上記 4 ターン目）。Claude は 200,000 トークンなので、**`claude_cli` の設定には `context_window = 200000` を書くことを推奨**（`docs/book/src/providers/catalog.md` に記載）。`context_compression` / `history_pruning` は既定で無効。長い会話では有効化を検討する（要約は追加の `claude` 問い合わせを使うため、本書では実機未検証）。
- 本家の既定の `runtime_profile`（`max_tool_iterations` など）は変えなくてよい。

##### 見つかった問題と直したこと

| 問題 | 対応 |
|---|---|
| 道具結果・利用者の文章に `</turn>` `<turn role="user">` `</conversation>` が含まれると、トランスクリプトの枠を偽装して、偽の利用者ターンを差し込める（プロンプトインジェクションの足場）。実機では偽の `<tool_call>` を仕込んだファイルをモデルが無視したが、枠の偽装は試していない（推測: モデル次第で通る） | `build_conversation` で内容中の `<turn`・`</turn`・`<conversation`・`</conversation` だけを `&lt;` に置換（道具呼び出しの XML は無加工）。単体テスト `framing_tags_inside_content_cannot_forge_a_turn` |
| 大きな履歴（約 720 KB）の安全性が未検証 | 偽 `claude` の単体テスト `large_multi_tool_history_arrives_intact_on_stdin` |
| 32,000 トークン仮定による履歴の欠落 | 文書化（`context_window = 200000` 推奨） |

##### 検証（2026-12-03、macOS 27、Claude Code 2.1.311）

- `cargo fmt --all -- --check` が通る（`FMT_OK`）。`cargo clippy -p zeroclaw-providers -p zeroclaw-runtime --all-targets -- -D warnings -A clippy::nonminimal_bool` が警告なしで終了（`Finished dev profile`、exit 0。`-A` が要る理由は §8.4 と同じ）。
- `cargo test -p zeroclaw-providers --lib claude_cli`: `test result: ok. 41 passed; 0 failed; 1 ignored`（S1 の 39 件 + 枠タグのエスケープ + 約 720 KB の履歴）。
- `cargo test -p zeroclaw-providers`: lib `2333 passed; 0 failed; 6 ignored`、ほか結合テストも全て ok。
- `cargo test -p zeroclaw-runtime` は `6452 passed; 2 failed; 10 ignored`。落ちた 2 件は `relay::local_dial_tests::a_closed_route_releases_a_dial_parked_on_a_stalled_listener` と `a_dial_that_never_connects_ends_on_its_own_budget`（`could not stall a loopback connect: the listener backlog never filled`）。**ikotera-v0.2.0 の worktree でも同じ 2 件が同じ文言で落ちる**ため、今回の変更とは無関係の既存の問題（macOS 27 のループバックの待ち行列の挙動に依存するテスト。推測）。

##### usage が `ChatResponse` に載らない件

- 原因: 本家の既定の `chat`（`zeroclaw-api/src/model_provider.rs` の `async fn chat`）が `chat_with_history`（`String` を返す）を呼んで `ChatResponse { usage: None, ... }` を作るため。そのためトレースの `llm_response` は `input_tokens: null`、`cost_usd: null`（S1 のトレースで確認）。
- 小さく直す案: (a) `chat` を上書き（Q9 の決定と矛盾） (b) 本家の trait に `chat_with_history_usage`（既定は `chat_with_history` を呼んで usage `None`）を足し、既定の `chat` がそれを呼ぶ。(b) は `zeroclaw-api` の公開 trait の変更で本家への別 PR になる。
- 決定: Q9 と矛盾するため実装せず、§9.2 の Q11 に未決として記録。トークン数は DEBUG ログ（`claude_cli: request usage`）で取れる。

---

## 9. 未決事項

### 9.1 決定済み

| ID | 論点 | 決定 |
|---|---|---|
| Q1 | リポジトリ | 公開フォーク `ikotera/zeroclaw`（利用者の選択、2026-12-03） |
| Q2 | ブランチ | 本家の `master` は本家の写しとして触らない。このフォークの作業と PLAN.md は `main` に置き、`main` へ直接 commit・push する（共通規約）。本家への PR は `upstream/master` から切った別ブランチに、提供元の変更だけを載せる（本家 AGENTS.md: master へ直接 push しない、1 PR 1 関心事） |
| Q3 | 版の付け方 | 本家の `Cargo.toml` の版（0.9.0）は変えない（本家と衝突するため）。このフォークの版は PLAN §10 とタグ `ikotera-v<版>` で管理する。テンプレートの `bump_version.sh` は使わない |
| Q4 | PLAN.md・WISHLIST.md の置き場所 | `main` の直下。PR 用のブランチには含めない |
| Q5 | 本家の AGENTS.md・CLAUDE.md | 本家のものをそのまま使う（テンプレートで上書きしない） |
| Q8 | 接続方式 | B（公式 `claude` を `-p --input-format stream-json --output-format stream-json --verbose` で常駐・直接起動）。A（ACP アダプター）は不採用、将来の拡張として残す（利用者の決定 2026-12-03） |
| Q9 | 道具呼び出し | (1) 文章内 XML。本家の既定の `ModelProvider::chat` を上書きしない。MCP 方式は不採用（利用者の決定 2026-12-03） |
| Q10 | 提供元の名前 | `claude_cli`（別名 `claude-cli`）。`claude-code` は本家が anthropic の別名として使用済み（利用者の決定 2026-12-03） |

### 9.2 未決

| ID | 論点 | 選択肢 | AI の推奨 |
|---|---|---|---|
| Q6 | 入れ替え先（S5） | (a) `~/.local/bin/zeroclaw` に置き、Homebrew 版より PATH で優先 (b) Homebrew 版をアンインストールして置き換え | (a)。Homebrew 版を残しておけば戻せる |
| Q7 | 本家に PR を出すか | 出す／出さない | 出す。フォークの保守を減らせる。出す前に利用者が確認する |
| Q11 | `ChatResponse.usage` を載せる方法（§8.5） | (a) `claude_cli` で `chat` を上書き（Q9 の決定に反する。既定の XML 付加の複製が要る） (b) 本家の `ModelProvider` に `chat_with_history_usage`（既定は usage なし）を足し、既定の `chat` から呼ぶ（本家への別 PR） (c) 載せない（DEBUG ログで足りる） | (c) を当面維持。課金・予算の計測が必要になったら (b) を本家に提案 |

---

## 10. 版の履歴

| 版 | 日付 | 内容 |
|---|---|---|
| （未発行） | 2026-12-03 | PLAN.md・WISHLIST.md の作成、フォークの作成 |
| ikotera-v0.1.0 | 2026-12-03 | S0 完了。接続方式 B・XML の道具呼び出し・名前 `claude_cli` を決定（Q8〜Q10） |
| ikotera-v0.2.0 | 2026-12-03 | S1 完了。提供元 `claude_cli` のコア（設定の型、起動、1回の会話、取り消し、エラーの扱い、単体テストと実機の確認）。詳細は §8.4 |
| ikotera-v0.3.0 | 2026-12-03 | S2 完了。長い会話・複数の道具結果の実機確認、トランスクリプトの枠タグのエスケープ、大きな履歴の単体テスト、`context_window` 推奨の文書化。詳細は §8.5 |

---

## 11. 性能の上限と計測記録

### 11.1 上限

| 項目 | 上限 | 計測方法 |
|---|---|---|
| 待機中の ZeroClaw の RSS | 60 MB 以下 | `ps -o rss=` |
| 待機中の CPU | 10秒で 0.1 秒未満 | `ps -o time=` の増分 |
| 問い合わせ1回の追加 RSS（Claude Code 側を含む） | 方式 B で 400 MB 以下（目安） | `/usr/bin/time -l`、`ps` で子プロセスも |
| 道具を2回使う作業の応答時間 | 30 秒以下（目安） | 実測 |

### 11.2 計測記録

| 日付 | 項目 | 条件 | 結果 |
|---|---|---|---|
| 2026-12-03 | ZeroClaw 単体の1ターン | v0.9.0、ChatGPT（Codex）接続 | 最大 RSS 約 38 MB、CPU 約 0.35 秒 |
| 2026-12-03 | `claude -p` 1回 | Claude Code 2.1.311、haiku | 最大 RSS 約 370 MB、CPU 約 2.6 秒、4.6 秒 |
| 2026-12-03 | 中継（試験1）経由の道具2回の作業 | master 0907606、claude-code-api-rs 改変版 | 問い合わせ4〜5回、16〜38 秒。スキルの自動作成を確認 |
| 2026-12-03 | S0 方式 A（ACP）の RSS | claude-agent-acp 0.114.0、公式 claude 2.1.311、haiku、道具なし、プロセスツリー合計 | アダプター起動 0.5 秒後 約 120 MB、`session/new` 後 約 260〜310 MB、問い合わせ中の最大 約 380〜405 MB（XML 試験の実行で 546 MB、最大 5 プロセス） |
| 2026-12-03 | S0 方式 A の CPU・時間・トークン | 同上 | 待機 10 秒の CPU +0.21〜0.24 秒、累積 約 1.7 秒（2 回後）、`session/new` 0.44 秒、応答 0.9 / 1.2 秒。1 回目の入力 約 580 トークン（最上位 `systemPrompt` 置き換え時。既定のプリセットは約 52,400） |
| 2026-12-03 | S0 方式 B（stream-json）の RSS | 公式 claude 2.1.311、haiku、`--tools ""`、1 プロセス | 起動 0.5 秒後 約 196 MB、最大 約 223〜238 MB（MCP を渡すと約 270 MB、2 プロセス） |
| 2026-12-03 | S0 方式 B の CPU・時間・トークン | 同上 | 待機 10 秒の CPU +0.18 秒、累積 0.59 秒（1 回後）→ 0.70 秒（2 回後）。起動から最初の応答 1.65 秒、2 回目以降 約 0.9〜1.0 秒。1 回の入力 約 575 トークン（`--system-prompt` 置き換え時） |
| 2026-12-03 | S1 実機: `zeroclaw agent -a main -m PONG`（`claude_cli`、haiku） | ZeroClaw 本体は release ビルド、`claude` 2.1.311、一言応答 | 1.77 秒、最大 RSS 約 250 MB（`/usr/bin/time -l`、子の `claude` を含む最大値） |
| 2026-12-03 | S1 実機: 道具2回（`glob_search` → `file_read`）の読み取り作業 | 同上、3 回の問い合わせ | 4.72 秒（§11.1 の目安 30 秒以内）、最大 RSS 約 250 MB（目安 400 MB 以内） |
| 2026-12-03 | S1 実機: 同種の作業 + スキルの自動作成 | 同上、`--log-level debug` | 8.95 秒（スキルの作成を含む）、最大 RSS 約 253 MB。`skills/.../SKILL.md` が作られた |
| 2026-12-03 | S2 実機: 5 ファイルを並列に読む | haiku、問い合わせ 2 回（道具 5 件を 1 応答で並列）+ スキル作成 1 回 | 10.84 秒、最大 RSS 約 254 MB |
| 2026-12-03 | S2 実機: 6 ターンの対話（約 90 KB のファイルを 2 回含む） | 問い合わせ 13 回、`context_window` 未設定 | 27.0 秒、最大 RSS 約 254 MB、入力トークン 約 21,200 → 約 52,000（4 ターン目で履歴トリム） |
| 2026-12-03 | S2 実機: 3 ターン（約 90 KB を 3 回） | `context_window = 200000`、問い合わせ 6 回 | 11.5 秒、最大 RSS 約 251 MB、入力トークン 約 21,200 → 約 51,500（横ばい）、トリムなし |

---

## 12. 気づきの台帳（distill 待ち）

| 日付 | 気づき | 出自（Step・R） | 状態 |
|---|---|---|---|
| 2026-12-03 | macOS 27 では、strip した proc-macro の dylib が `mis-aligned LINKEDIT string pool` で読み込めず Rust のビルドが落ちる。`CARGO_PROFILE_RELEASE_STRIP=none` で回避 | 試験1 | 候補 |
| 2026-12-03 | OpenAI 互換の中継で Claude Code をつなぐ方式は、毎回の起動（約 370 MB・2 秒）と道具呼び出しの推測変換が支配的で、本体の軽さが活きない | 試験1 | 候補 |
| 2026-12-03 | `claude-agent-acp` は既定のモード（`auto`）で組み込みの Bash（`echo`）や MCP の道具を確認なしで実行し、`default` でも読み取りだけのコマンドは確認しない。権限の拒否だけに頼らず、道具の無効化（`tools: []`）を主にする | S0 | 候補 |
| 2026-12-03 | Claude Code のシステムプロンプトは置き換えで約 52,000 → 約 600 トークンに下がる（A は最上位の `systemPrompt`、B は `--system-prompt`）。Claude Code 経由の「重さ」の大半は既定のプロンプトで、置き換えると設定・道具の遮断も含め 1 回あたりの負荷が大きく下がる | S0 | 候補 |
| 2026-12-03 | 本家の `claude-code` は既に `anthropic` への別名。新しい提供元の名前には使えない。Grok・Antigravity の提供元は `chat` を上書きして道具を捨てており、上書きしなければ既定の `chat` が XML の道具説明を足してくれる | S0 | 候補 |
| 2026-12-03 | `remoteControlAtStartup` が有効な環境では、ACP 経由の Claude セッションに Remote Control が自動で接続され、claude.ai 上にセッションが公開される。ACP で使うときは `settings` で明示的に切る | S0 | 候補 |
| 2026-12-03 | Codex の `auth.json` を他のツールに取り込むと、認証の更新で片方がログアウトされる恐れがある。別にログインするのが安全 | 準備 | 候補 |
| 2026-12-03 | stream-json の入力は user メッセージ1件ごとに1ターン分の応答（`result`）が返る。履歴を複数メッセージに分けて送れないので、トランスクリプトを1メッセージにまとめて送る | S1 | 候補 |
| 2026-12-03 | 子プロセスのプロトコルが違っても、起動・stderr の排出・プロセスグループの後始末・タイムアウトは共通に切り出せる（`run_bounded_child`）。ACP とそれ以外で同じ安全策を共有できた | S1 | 候補 |
| 2026-12-03 | 既定の `ModelProvider::chat` は `chat_with_history`（文字列）経由なので `usage` が落ちる。トークンを課金・計測に渡したいなら `chat` の上書きか本家側の小さなフックが要る（S2 以降の検討） | S1 | 候補 |
| 2026-12-03 | 本家は提供元の `context_window` が未設定だと 32,000 トークンを仮定して履歴を落とす。Claude 系の提供元は `context_window = 200000` を必ず書く（書かないと 3〜4 ターンで「前のターンは省略された」と答える） | S2 | 候補 |
| 2026-12-03 | 複数ターンのトランスクリプトに、道具結果や利用者文の内容をそのまま埋めると、枠の閉じタグ（`</turn>` 等）で偽の利用者ターンを作れる。枠タグだけをエスケープし、道具呼び出しの XML は触らない | S2 | 候補 |
| 2026-12-03 | ZeroClaw の system prompt は全道具有効で 56,000 文字・約 21,000 トークン。Claude Code の既定（約 5 万）を避けても、道具・スキルを絞らないと 1 回の入力は 2 万トークン超（2 回目以降はキャッシュ読み取り） | S2 | 候補 |
| 2026-12-03 | clippy 1.96.0 は `zeroclaw-infra` の既存コードで `nonminimal_bool` の警告を出し、`-D warnings` が全体では通らない（本家 master の既存の問題） | S1 | 候補 |

---

## 13. 変更履歴

| 日付 | 内容 |
|---|---|
| 2026-12-03 | 初版作成 |
| 2026-12-03 | S1 完了（ikotera-v0.2.0）。提供元 `claude_cli` の実装・単体テスト・実機確認。§8.4 を追加し、§3・§6・§7.3・§8.2・§10・§11.2・§12 を更新 |
| 2026-12-03 | S2 完了（ikotera-v0.3.0）。§8.5 を追加し、§3・§7.3・§8.2・§9.2（Q11）・§10・§11.2・§12 を更新 |
| 2026-12-03 | S0 完了。利用者が方式 B・XML・`claude_cli` を決定（Q8〜Q10）、§1.3・§4.2・§8.2・§10 を更新 |
| 2026-12-03 | S0 の計測・実メッセージの記録（`docs/ikotera/s0/`）。§1.3・§4.2 に S0 の推奨を追記（決定は利用者の確認後）、§6・§11.2・§12 を更新。版は上げない |
