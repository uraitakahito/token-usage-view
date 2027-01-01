# はじめに

token-usage-view は、AI（Claude Code・Codex CLI）のトークンの使用量とコストを見せる画面。データは castlist の API（読むだけ）から読む。

画面は「概要」「レポート」「負荷との比較」の 3 つ（詳しくは [画面](screen.md)）。

- **概要**（`/`）: 期間とプロジェクトを選んで、コスト・トークン・cache 読みの割合・長い入力の割増と、model・役割・課題・セッションごとのコストを見る。
- **レポート**（`/paper`）: 「概要」と同じ数値を、印刷できる HTML のページで見る。model から役割、課題へのコストの流れも図で示す。
- **負荷との比較**（`/observatory`）: コスト・トークン・host の load・セッションを、同じ時間の軸で重ねて見る。

「概要」と「レポート」は、URL に `?session=<id>` を付けると、そのセッションだけの内容になる。

起こし方は [起動と運用](run.md)、バージョンの出し方は [release を出す](release.md)、作り方は [開発](development.md) にある。

- 画面は egui で書き、WebAssembly にしてブラウザで動かす。
- サーバー（`token-usage-view-server`）は、画面の file を配り、`/healthz` に答え、castlist に聞いて画面の形にした物を返す（`/api/usage`。[HTTP API](api.md)）。画面は、同じ源の `/api/…` だけを読む。既定では `127.0.0.1` で待ち受け、host の中からだけ届く。
- データは持たない。鍵も token も持たない。
- license は MIT。
