Hermes のような、自己学習的にスキルをアップデートする軽量なエージェントが欲しい
  - Rust など、システムリソースへの負荷が小さいもの

ZeroClaw をフォークして、Hermes と同様の形式（公式の Claude Code 経由）で Claude に接続できるようにする
  - Claude Max の契約枠で使う。サブスクリプションのトークンを ZeroClaw に保存しない

Hermes の自己改善スキルを参考に、同等の機能を ZeroClaw にも実装する（まず最小実装を試す）
  - teraclaw（ZeroClaw フォーク＋カスタム GUI）の gateway として使う

スキルは dotfiles で他のエージェントと共有せず、teraclaw 専用のスキルとして管理する
  - ただし、他の環境やクラウドへ設定やスキルを持ち出すポータビリティは確保する

承認の要求に引数の全文を載せる（teraclaw の承認カード用）
