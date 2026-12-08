# ikotera フォーク版 ZeroClaw の使い方

Claude Code 経由（Claude Max の枠）で Claude を使う提供元 `claude_cli` を足した ZeroClaw。日常用として `~/.local/bin/zeroclaw` に置いてある。Homebrew 版（`/opt/homebrew/bin/zeroclaw`）は消さずに残してあり、設定・データも別の場所なので混ざらない。

## 起動の仕方

```sh
zeroclaw agent -a main -m "質問や依頼"      # 一言で済ませる（1 回で終了）
zeroclaw agent -a main                      # 対話モード
zeroclaw status                             # 設定の場所・提供元・モデルの確認
zeroclaw --version                          # 例: zeroclaw 0.9.0 (ikotera-v0.6.0)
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
- スキルのフォルダは**ローカルだけの git リポジトリ**（remote なし）にもしてある。こちらは利用者が記録する長期の履歴。

```sh
# 変更を記録する（自動では commit されない。使った後や気になったときに実行）
scripts/ikotera-skills-snapshot.sh             # フォーク版リポジトリで実行

# 何が変わったか見る / 戻す（スキルのフォルダで）
cd ~/.zeroclaw/agents/main/workspace/skills
git log --oneline
git diff HEAD                                  # 未記録の変更
git checkout -- <スキル名>/SKILL.md            # 記録済みの版に戻す
git revert <commit>                            # 記録済みの変更を打ち消す
```

- 常駐の仕組み（launchd 等）は作っていない。記録は手動。気になるなら、`zeroclaw agent` を使った後に snapshot を実行する運用にする。
- 自己改善を止めたいときは `config.toml` の `[skills.skill_improvement] enabled = false`（会話中の `skill_manage` も消える）。会話中だけ止めるなら `in_conversation = false`。

## Homebrew 版に戻す

```sh
rm ~/.local/bin/zeroclaw
hash -r                                        # シェルの記憶を消す
which zeroclaw                                 # /opt/homebrew/bin/zeroclaw になる
```

`~/.zeroclaw` はそのまま残る（消してよいが、スキルの git 履歴も消える）。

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
- 詳細・計測は [PLAN.md](../../PLAN.md) の §8.4〜§8.7、§11。
