# ikotera フォーク版 ZeroClaw の使い方

Claude Code 経由（Claude Max の枠）で Claude を使う提供元 `claude_cli` を足した ZeroClaw。日常用として `~/.local/bin/zeroclaw` に置いてある。Homebrew 版（`/opt/homebrew/bin/zeroclaw`）は消さずに残してあり、設定・データも別の場所なので混ざらない。

## 起動の仕方

```sh
zeroclaw agent -a main -m "質問や依頼"      # 一言で済ませる（1 回で終了）
zeroclaw agent -a main                      # 対話モード
zeroclaw status                             # 設定の場所・提供元・モデルの確認
zeroclaw --version                          # 例: zeroclaw 0.9.0 (ikotera-v0.5.0)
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
- 設定の要点: エージェント `main`、提供元 `claude_cli`、モデル `sonnet`、`context_window = 200000`（書かないと本家が 32,000 トークンを仮定して履歴を落とす）、リスクプロファイル `balanced`（supervised・workspace_only）、メモリ sqlite、スキルの自動作成・自動改善が有効（既定の `cooldown_secs = 3600`、`nudge_interval_iterations = 10`）。
- モデルは `model = "haiku"` や `"opus"` にも変えられる（`claude` が受け付けるエイリアス）。

## スキルの場所と戻し方

自動作成・自動改善されたスキルは `~/.zeroclaw/agents/main/workspace/skills/` に入る。ここは**ローカルだけの git リポジトリ**（remote なし）にしてある。自動改善は書き換え前の版を残さないので、git が取り消しの手段になる。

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
- 自動改善を止めたいときは `config.toml` の `[skills.skill_improvement] enabled = false`。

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
- Web の管理画面（dashboard）: `scripts/ikotera-install.sh` が `cargo web build` でビルドし、ゲートウェイが自動で探す `~/Library/Application Support/zeroclaw/web/dist` に置く（`ZEROCLAW_SKIP_WEB=1` で省略）。使うときは `zeroclaw gateway start` を起動したまま、ブラウザで `http://127.0.0.1:42617/` を開き、`zeroclaw gateway get-paircode` で表示されるペアリングコードを入力する。管理画面からの会話では、スキルの自動作成・自動改善は動かない（#11332）。

## 注意

- スキルの自動作成・自動改善は **`zeroclaw agent`（CLI）の会話でだけ動く**。channel・webhook・gateway 経由では動かない（本家の既知の不具合 #11332）。
- 自動改善は依頼文の過剰な反映をしうる（その回限りの指示を一般化する）。改善前の版は上のスキルの git で戻す。
- 自動作成のスキル名は依頼文の先頭 64 文字から作られ、単語の途中で切れる（本家の仕様）。
- 子の `claude` は組み込みの道具を無効にし、権限の確認には拒否で答える。ZeroClaw の道具だけが使われる。
- 詳細・計測は [PLAN.md](../../PLAN.md) の §8.4〜§8.7、§11。
