# S0: 接続方式 A・B の試作と計測（記録）

日付: 2026-12-03。PLAN.md の S0 の根拠。Rust のコードは変更していない（試作は scratch の Python 数十行）。

- 方式 A: ACP。`@agentclientprotocol/claude-agent-acp` 0.114.0（npm、版固定）を起動し、stdio の JSON-RPC で `initialize` → `session/new` → `session/prompt`。実メッセージは [acp-messages.md](acp-messages.md)
- 方式 B: 公式 `claude` 2.1.311 を `-p --input-format stream-json --output-format stream-json --verbose` で常駐起動し、stdin に複数ターンを流す。実メッセージは [stream-json-messages.md](stream-json-messages.md)
- 共通条件: モデル haiku（Haiku 5.5）、作業フォルダは専用の空フォルダ、子の環境変数は `PATH HOME USER TMPDIR LANG SHELL` のみ。A は `CLAUDE_CODE_EXECUTABLE` で公式 `claude` 2.1.311 を指定
- 利用枠: `claude` への問い合わせは合計 23 回（目安 25 回以内）。計測は各条件 1〜数回で、統計的な精度はない

## 1. 結論（S0 の推奨。決定は利用者の確認後）

| 項目 | 推奨 | 主な理由 |
|---|---|---|
| 接続方式 | **B（stream-json の常駐）** | 追加の Node.js 層が要らず、RSS は A の約 6 割（約 235 MB 対 約 380 MB）、プロセスは 1 つ。道具の無効化・設定の遮断・システムプロンプトの置き換えがコマンドラインの旗だけで済む |
| 道具呼び出し | **(1) 文章内 XML（`<tool_call>` + JSON）** | 本家の既定の `ModelProvider::chat` が、ネイティブ道具に非対応の提供元に自動で XML 方式の道具説明を足す。承認・記録・スキルの自動作成（`extract_tool_calls_from_history`）がそのまま働く。Claude は 6/6 で形式を守った |
| 提供元の名前 | `claude_cli`（別名 `claude-cli`） | 既存の `grok_cli`・`antigravity_cli` に合わせる。`claude-code` は本家が既に `anthropic` への別名として使っているため避ける |

## 2. 方式 A（ACP）

動いた。`initialize` は 0.02 秒、`session/new` は約 0.4 秒、`session/prompt` が `stopReason: end_turn`（`usage` 付き）を返す。

### 2.1 確かめた項目

| 項目 | 結果 |
|---|---|
| `initialize` の形 | `protocolVersion: 1`、`agentCapabilities`（`mcpCapabilities`・`promptCapabilities.image`・`sessionCapabilities.systemPrompt.mode.override` 等）、`agentInfo.version: 0.114.0`、`authMethods: []`（`claude` 自身のログインを使うため認証メソッド無し）。本家 `acp_cli` の `authenticate` は不要（`select_auth` が `None` を返す形で足りる） |
| 組み込みの道具の無効化 | できる。`session/new` の `_meta.claudeCode.options.tools: []`。無効時にモデルへ道具の一覧を聞くと `NONE` |
| 利用者の設定（CLAUDE.md・設定）の遮断 | `_meta.claudeCode.options.settingSources: []` を渡せる（アダプターは既定で `user, project, local` を読む）。ただし **`remoteControlAtStartup` が有効な環境では、最初の返答に「Remote Control connected: claude.ai/code/…」の案内が混ざり、セッションが外部に公開される**。`options.settings: {"remoteControlAtStartup": false}` で止まった。遮断は「`settingSources` 空＋`settings` で明示的に切る」の組み合わせが必要 |
| システムプロンプトの置き換え | `session/new` の**最上位**の `systemPrompt: {mode: "override", content: [{type: "text", text}]}` で効く。1回目の入力は約 52,000 トークン → 約 580 トークンに下がった。`_meta.systemPrompt`（文字列）では下がらず、効いていないと判断した（原因までは未確認） |
| 権限要求への拒否 | できる。組み込みの Bash を有効にして `default` モードにし `touch` を頼むと `session/request_permission`（選択肢 `allow_once`・`allow_always`・`reject_once`）が来る。`optionId: "reject"` を返すとファイルは作られず、Claude は「拒否された」と返答した。本家 `acp_cli` の `RejectOnce` 方針でそのまま応えられる |
| **既定のモードは危険** | `session/new` の既定の `currentModeId` は `auto`。この状態で組み込みの Bash を有効にすると、`touch` でなく `echo` を頼んだ場合は**権限要求なしで実行された**（`default` モードでも読み取りだけのコマンドは確認なしで実行）。MCP の道具も `auto` では確認なしで実行された。fail-closed にするには `tools: []` を主とし、権限拒否は二重の備えと位置付ける |
| `mcpServers` を渡せるか | 渡せる。`session/new` の `mcpServers`（stdio: `name`・`command`・`args`・`env`）。試作の MCP サーバー（道具 `zc_word_count`）が `mcp__zcfake__zc_word_count` として呼ばれ、`tool_call` → `tool_call_update`（`rawInput`・`rawOutput`）の通知が来た |
| 公式 `claude` の指定 | `CLAUDE_CODE_EXECUTABLE` で可能。ただし Homebrew の 2.1.311 は、アダプターが既定で使う「設定と MCP を stdin で渡す方式」（2.1.326 / 2.1.328 以上が必要）に非対応で、`settings` を渡すと `session/new` が `unknown option '--initialize-fields=settings'` で失敗した。`settingsDelivery: "argv"`・`mcpServersDelivery: "argv"` を渡すと動く。指定しない場合、アダプターは自分の npm 依存に入っている別の `claude`（2.1.333、約 380 MB）を使う |
| 実行ファイルの配置 | `npm install` で 115 パッケージ・約 463 MB（同梱の `claude` を含む） |

### 2.2 計測（haiku、道具なし、システムプロンプト置き換え。ps でプロセスツリー合計）

| 項目 | 値 |
|---|---|
| アダプター起動 0.5 秒後の RSS | 約 120 MB（Node.js のみ、1 プロセス） |
| `session/new` 後の RSS | 約 260〜310 MB（アダプター + `claude`） |
| 問い合わせ中を含む最大 RSS | 約 380〜405 MB（道具の XML 試験の実行では 546 MB、最大 5 プロセス） |
| 待機 10 秒の CPU 増分 | 0.21〜0.24 秒（常駐中の `claude` 分） |
| 累積 CPU（2 回問い合わせ後） | 約 1.7 秒 |
| 応答時間（`PONG` を返すだけ） | 1 回目 0.9 秒、2 回目 1.2 秒（`session/new` 0.44 秒は別） |
| トークン（1 回目） | 入力 2 + キャッシュ書き込み 573 + 出力 5（システムプロンプト置き換え時）。既定のプリセットのままだと約 52,400 |
| トークン（2 回目） | 報告値に約 50,800 のキャッシュ読み取りが載った。置き換え時でも出る理由は未確認（アダプターが別の問い合わせを同じセッションで行っている可能性） |

## 3. 方式 B（stream-json の常駐）

動いた。入力は 1 行 1 JSON（`{"type":"user","message":{"role":"user","content":"…"}}`）、出力は `system/init` → `assistant` → `result`（`usage`・`duration_ms`・`permission_denials` 付き）。

### 3.1 確かめた項目

| 項目 | 結果 |
|---|---|
| 組み込みの道具の無効化 | できる。`--tools ""`。`system/init` の `tools` が `[]` |
| 利用者の設定の遮断 | `--setting-sources ""`（空）で、init の `plugins` は組み込みのみ、`mcp_servers` は空。`--strict-mcp-config` で MCP も遮断。Remote Control の案内は出なかった。ただしセッションの記録・メモリーの置き場所は `~/.claude/projects/<cwd 由来>/` のまま（`--no-session-persistence` で記録を止められる）。`--bare` は API キー認証専用のため使えない（契約枠のログインを使えない） |
| システムプロンプトの置き換え | `--system-prompt "…"` で効く。入力は 1 回目で約 575 トークン。`--append-system-prompt` は追加のみ |
| 権限 | `--permission-mode dontAsk` で、組み込みの Bash を有効にして `touch` を頼むと実行されず、result の `permission_denials` に記録され、Claude は拒否を認識して返答した（ファイルは作られなかった）。`-p` では対話の権限要求は来ない（A の `request_permission` に当たるものが無く、許可しない道具は黙って拒否） |
| `--mcp-config` | 渡せる（JSON 文字列可）。`dontAsk` では MCP の道具も拒否され `permission_denials` に入った。`--allowedTools mcp__zcfake__zc_word_count` を足すと実行された |
| 子プロセス | 1 つ（MCP を渡すと +1） |

### 3.2 計測（haiku、道具なし、`--system-prompt` 置き換え）

| 項目 | 値 |
|---|---|
| 起動 0.5 秒後の RSS | 約 196 MB（1 プロセス） |
| 待機 2 秒後 | 約 215 MB |
| 問い合わせ中を含む最大 RSS | 約 223〜238 MB（MCP を渡すと約 270 MB、2 プロセス） |
| 待機 10 秒の CPU 増分 | 0.18 秒 |
| 累積 CPU | 1 回目後 0.59 秒、2 回目後 0.70 秒、3 回 + 待機 10 秒後 1.10 秒 |
| 応答時間（起動から最初の `result`） | 1.65 秒（冷えた起動を含む） |
| 応答時間（2 回目以降、`PONG` のみ） | 約 0.9〜1.0 秒。**常駐による短縮は約 0.7 秒（起動分）**で、2 回目以降の問い合わせ自体は 1 回目と同程度 |
| トークン | 1 回目 入力 2 + キャッシュ書き込み 573、2 回目以降も 1 回あたり数百（XML の道具説明を入れた場合も 1 回あたり 350〜460 書き込み + 519 読み取り） |

参考: 本家の ZeroClaw 単体は約 38 MB。PLAN §11 の参考値 `claude -p` 1 回（既定のプロンプト）は最大 RSS 約 370 MB・CPU 約 2.6 秒・4.6 秒。

## 4. 道具呼び出し方式（本家コードの調査）

### 4.1 本家の Grok / Antigravity 提供元の扱い

- どちらも `acp_cli` の one-shot（問い合わせごとに起動 → `initialize` → `session/new` → `session/prompt` → 終了）。`session/new` の `mcpServers` は常に `[]`、クライアント能力は `fs`・`terminal` とも `false`
- `chat` を上書きして `ChatRequest.tools` を**無視**し、`tool_calls` は常に空（モジュール冒頭の注記「Native ZeroClaw tool calls are not emitted」）。つまり本家の ACP 提供元は ZeroClaw の道具を使えない「チャット専用」
- 子は ZeroClaw のネイティブな承認の外で動く道具を持つエージェントとして扱い、既定は `--sandbox strict --permission-mode dontAsk --tools ""`（組み込みの道具なし）、権限要求は `RejectOnce`、環境変数は許可リスト、作業フォルダは絶対パスの明示が必須
- 渡すのは system prompt と最後の user メッセージだけ（履歴は渡さない）。Antigravity は `_meta.antigravity.systemPrompt.append` でシステムプロンプトを渡す

### 4.2 (1) 文章内 XML

- 本家の `ModelProvider::chat`（`zeroclaw-api/src/model_provider.rs`）の既定実装は、`supports_native_tools()` が偽で `request.tools` がある場合に、`TOOL_CALL_PROTOCOL_INSTRUCTIONS`（`<tool_call>{"name","arguments"}</tool_call>`）と `### Available Tools` を system メッセージに足して `chat_with_history` を呼ぶ。`chat` を上書きしなければ、新しい提供元は道具呼び出しをタダで受け取れる（Grok・Antigravity は上書きして捨てている）
- パース（`zeroclaw-tool-call-parser`）、承認、tool receipts、`extract_tool_calls_from_history`（`loop_.rs` から、道具呼び出しが 2 回以上でスキル自動作成。native JSON と XML の両方を数える）はすべて本家の既存経路
- 試験（haiku、本家と同じ文言の `## Tool Use Protocol` をシステムプロンプトに置換して渡した。A・B 合わせて 6 回）: すべて `<tool_call>\n{"name": …, "arguments": {…}}\n</tool_call>` の形式を守った。内訳: 単一呼び出し 2 回（A・B）、`<tool_result>` を返した後の続き 2 回（A・B。うち B は結果の説明文＋続きの `<tool_call>` を 1 応答に混在）、日本語・引用符・アポストロフィ入りの引数での 2 件同時呼び出し 1 回（JSON が有効にエスケープされた）、`<tool_result>` を受けた後の最終回答 1 回（ツールを使わず要約）。本家のパーサーには通していない（Rust は触らない方針）。S1 で単体テストにする
- 課題: 履歴の渡し方。本家の one-shot は最後のメッセージしか渡さない。XML 方式で道具の往復を回すには、`<tool_result>` を含む履歴を渡す必要がある（常駐セッションなら差分だけ送る）。S1・S4 の設計事項

### 4.3 (2) MCP

- A・B どちらでも Claude Code に MCP サーバーを渡せ、Claude 本来の道具呼び出しが使える（実測済み）
- ただし道具の実行は Claude Code のターンの内側で完結する。ZeroClaw の承認・tool receipts・履歴は経由せず、`extract_tool_calls_from_history` は何も数えないため、スキルの自動作成の前提（道具呼び出し 2 回以上）が成立しない。ZeroClaw が MCP サーバーを兼ねて記録を返す案は可能だが、承認の二重化と履歴への反映を自作することになる。本家に同じ型が無い
- 結論: R-001（スキルの自動作成・改善）を成立させるには (1) が筋。(2) は将来の拡張

## 5. 作業中に分かった注意点

- 方式 A は設定の遮断が多層（`settingSources`・`settings`・`tools`・`systemPrompt` の位置・モード・配信方式）で、1 つ漏れると 52,000 トークンの既定プロンプトや Remote Control の公開が混ざる。方式 B は旗が少なく、漏れが `system/init` の一覧で確認できる
- 方式 A は `claude-agent-acp` が `claude` を 2 つ（利用者のものと同梱）持ち得る。「公式の `claude` を改変せず利用者のログインで動かす」方針の説明が方式 B より複雑になる
- 両方式とも、haiku 以外・長い会話・実際のスキル作成の負荷は未計測（S3 で計測）
