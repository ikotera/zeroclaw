# ikotera フォーク版 ZeroClaw の使い方

Claude Code 経由（Claude Max の枠）で Claude を使う提供元 `claude_cli` を足した ZeroClaw。日常用として `~/.local/bin/zeroclaw` に置いてある。Homebrew 版（`/opt/homebrew/bin/zeroclaw`）は消さずに残してあり、設定・データも別の場所なので混ざらない。

## 起動の仕方

```sh
zeroclaw agent -a main -m "質問や依頼"      # 一言で済ませる（1 回で終了）
zeroclaw agent -a main                      # 対話モード
zeroclaw status                             # 設定の場所・提供元・モデルの確認
zeroclaw --version                          # 例: zeroclaw 0.9.0 (ikotera-v0.8.0)
```

- どちらの版が動くかは `which -a zeroclaw` で分かる。`~/.local/bin` が先頭側にあるので、フォーク版が優先される。
- フォーク版かどうかは `--version` の括弧内（`ikotera-v...`）で見分ける。Homebrew 版は `(unknown)`。`Cargo.toml` の版（0.9.0）は本家と合わせてあり、変えていない。
- `claude` に事前にログインしておく（ZeroClaw はログイン情報を保存・中継しない）。
- 問い合わせごとに `claude` を起動して終了するため、待機中の負荷はない。1 回の応答の目安は一言で約 1.5 秒、最大 RSS は約 230 MB（`claude` を含む）。

## 設定の場所

| 内容 | 場所 |
|---|---|
| 設定ファイル | `~/.zeroclaw/config.toml` |
| データ（メモリ・セッション） | `~/.zeroclaw/data/` |
| エージェント `main` の作業フォルダ | `~/.zeroclaw/agents/main/workspace/` |
| `claude` の作業フォルダ（専用。利用者の CLAUDE.md・メモリを読ませない） | `~/.zeroclaw/claude-cwd/` |

- Homebrew 版は `/opt/homebrew/var/zeroclaw`（Homebrew の場所を検出して使う）。フォーク版は `~/.zeroclaw`。互いに触れない。
- 設定の要点: エージェント `main`、提供元 `claude_cli`、モデル `sonnet`、`context_window = 200000`（書かないと本家が 32,000 トークンを仮定して履歴を落とす）、リスクプロファイル `balanced`（supervised・workspace_only。`read_skill`・`skill_manage` は自動承認）、メモリ sqlite。
- スキル（v0.6.0 から）: `prompt_injection_mode = "compact"`（スキルは名前と説明だけをプロンプトに置き、中身は `read_skill` で読む）、`[skills.skill_improvement] enabled = true`・`in_conversation = true`（会話中のエージェントが `skill_manage` でスキルを作り・直す）・`nudge_interval_iterations = 3`（1 ターンで道具を 3 ラウンド以上使ったら、応答の後に裏で見直す）。機械的な自動作成（`[skills.skill_creation]`）は off。
- モデルは `model = "haiku"` や `"opus"` にも変えられる（`claude` が受け付けるエイリアス）。

## スキルの場所と戻し方

エージェントが作った・直したスキルは `~/.zeroclaw/agents/main/workspace/skills/` に入る。

- 書き換えのたびに、変更前の版が `skills/.history/<スキル名>/<日時>.SKILL.md` に残る（1 スキル 20 版まで）。会話で「さっきのスキルの変更を戻して」と頼めば、エージェントが `skill_manage restore` で戻す。手で戻すなら、その版を `SKILL.md` にコピーする。
- `~/.zeroclaw` は**ローカルだけの git リポジトリ**（remote なし）にしてあり、スキルもそこで記録する。こちらは利用者が記録する長期の履歴（下の「持ち出し」）。

```sh
# 変更を記録する（自動では commit されない。使った後や気になったときに実行）
scripts/ikotera-home.sh export                 # フォーク版リポジトリで実行（下の「持ち出し」）

# 何が変わったか見る / 戻す（v0.7.0 から ~/.zeroclaw 全体が 1 つのリポジトリ）
cd ~/.zeroclaw
git log --oneline -- agents/main/workspace/skills
git diff HEAD -- agents/main/workspace/skills  # 未記録の変更
git checkout -- agents/main/workspace/skills/<スキル名>/SKILL.md   # 記録済みの版に戻す
git revert <commit>                            # 記録済みの変更を打ち消す
```

- 常駐の仕組み（launchd 等）は作っていない。記録は手動。気になるなら、`zeroclaw agent` を使った後に snapshot を実行する運用にする。
- 自己改善を止めたいときは `config.toml` の `[skills.skill_improvement] enabled = false`（会話中の `skill_manage` も消える）。会話中だけ止めるなら `in_conversation = false`。

## 設定とスキルの持ち出し（teraclaw のホーム、v0.7.0 から）

`~/.zeroclaw` は git のリポジトリ（ローカルのみ、remote なし）になっていて、持ち出すものだけを記録する。管理は `scripts/ikotera-home.sh`。

| 区分 | 中身 |
|---|---|
| 記録する（持ち出す） | `agents/<名前>/workspace/skills/`（スキル）、`agents/<名前>/workspace/*.md`（ペルソナのファイル: IDENTITY・SOUL・USER・AGENTS・TOOLS・HEARTBEAT・MEMORY）、`portable/config.toml`（`config.toml` からトークンと暗号化された値を除き、`$HOME` を `~` にした写し） |
| 記録しない | `config.toml`（ペアリングのトークンを含む）、`.secret_key`、`data/`（記憶 brain.db・会話・状態・端末・管理画面のトークン）、`claude-cwd/`、スキルの変更前の版（`skills/.history/`）、エージェントが作業フォルダに書いたその他のファイル |

```sh
cd ~/Github/zeroclaw
scripts/ikotera-home.sh status    # 未記録の変更と、config.toml が写しより新しいか
scripts/ikotera-home.sh export    # 写しを作り直し、秘密の検査をして commit（スキルの変更もここで記録）
scripts/ikotera-home.sh check     # 記録済みのファイルに秘密らしいものが無いか
```

- 記録は手動（自動の commit はしない）。エージェントがスキルを直すたびの版は `skills/.history/` に残り、git は利用者が区切りで残す長期の履歴（`scripts/ikotera-skills-snapshot.sh` は `export` を呼ぶだけになった）。
- commit の前に pre-commit フックが、`config.toml`・`.secret_key`・`data/`・`*.db` などの混入と、`enc2:`・API キー・秘密鍵の形の文字列を拒否する。
- S5 で作ったスキルのフォルダの git（空の初期 commit のみ）は `~/.zeroclaw/.home-migrated/` に移して残してある（消していない）。

### 別の環境（別の Mac・Linux・クラウド）へ移す

```sh
# 移す先で（ZeroClaw のフォーク版と claude を入れた後）
git clone <remote> ~/.zeroclaw                 # ~/.zeroclaw がまだ無い場合
cd <zeroclaw のフォークのリポジトリ>
scripts/ikotera-home.sh import                 # portable/config.toml から config.toml を作る（~ をその環境の $HOME に、claude-cwd を作る）
claude                                          # その環境で claude にログインする（ログイン情報は持ち出さない）
zeroclaw status
zeroclaw skills list --agent main
```

- `import` は、既にある `config.toml` を `config.toml.bak-<日時>` に退避し、その中のトークンの行（ペアリング等）は新しい `config.toml` の同じ節に引き継ぐ。
- 記憶（`data/memory/brain.db`）と会話は移らない。本家に記憶の書き出し・取り込みのコマンドが無いため（`zeroclaw memory list` で中身を見ることはできる）。
- Linux では `~/.zeroclaw` の場所は同じ。Web の管理画面の置き場所は `~/.local/share/zeroclaw/web/dist`（`scripts/ikotera-install.sh` が置く）。

### remote（GitHub の非公開リポジトリ）を足す

```sh
gh repo create <名前> --private                # GitHub に非公開のリポジトリを作る（利用者が判断して実行）
cd ~/.zeroclaw
git remote add origin https://github.com/<アカウント>/<名前>.git
scripts/ikotera-home.sh check && git push -u origin main
```

- 公開リポジトリにはしない（ペルソナのファイル・スキルに利用者の情報が入りうる）。

## Homebrew 版に戻す

```sh
rm ~/.local/bin/zeroclaw
hash -r                                        # シェルの記憶を消す
which zeroclaw                                 # /opt/homebrew/bin/zeroclaw になる
```

`~/.zeroclaw` はそのまま残る（消してよいが、スキル・ペルソナの git 履歴も消える。remote を足していれば戻せる）。

## 更新の仕方

```sh
cd ~/Github/zeroclaw
scripts/ikotera-install.sh                     # main を pull → release ビルド → ~/.local/bin に install
```

- ビルドは macOS 27 の回避策（`CARGO_PROFILE_RELEASE_STRIP=none`）と LTO オフを自動で付ける。初回は十数分以上かかる。ビルドの出力先を分けたいときは `CARGO_TARGET_DIR` を指定する。
- `--no-pull` を付けると pull を省く。
- Web の管理画面（dashboard）: `scripts/ikotera-install.sh` が `cargo web build` でビルドし、ゲートウェイが自動で探す `~/Library/Application Support/zeroclaw/web/dist` に置く（`ZEROCLAW_SKIP_WEB=1` で省略）。使うときは `zeroclaw gateway start` を起動したまま、ブラウザで `http://127.0.0.1:42617/` を開き、`zeroclaw gateway get-paircode` で表示されるペアリングコードを入力する。管理画面や `/ws/chat` からの会話でも、v0.6.0 からスキルの見直しが応答の後に裏で走る（同時に 1 つまで）。

## 注意

- 会話中のスキルの作成・修正は、CLI（単発・対話）と gateway のどちらでも動く。裏の見直しは CLI の単発（`-m`）と gateway の会話で動き、CLI の対話モード・channel・webhook では動かない（本家の #11332 の残り）。
- 自己改善はその回限りの指示を一般化しうる。変更前の版は `skills/.history/` に残るので、`restore` で戻す。
- 会話中にスキルを直した直後の 1 時間は、裏の見直しはそのスキルを書き換えない（`cooldown_secs`）。
- 子の `claude` は組み込みの道具を無効にし、権限の確認には拒否で答える。ZeroClaw の道具だけが使われる。
- 承認の要求（v0.8.0 から）: gateway の WebSocket（`/ws/chat`）の `approval_request` に、引数の全文 `arguments`（秘密らしいキーの値は `[redacted]`、値は切らない、合計 64 KB まで。超えたら `arguments_truncated: true`）が付く。teraclaw の承認カードはこれを省略せずに出す。従来の `arguments_summary`（値ごとに 80 字で切った要約）はそのまま。新しい版を使うには gateway を起動し直す。
- 詳細・計測は [PLAN.md](../../PLAN.md) の §8.4〜§8.7、§11。
