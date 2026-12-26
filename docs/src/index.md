# はじめに

token-usage-view は、AI（Claude Code・Codex CLI）のトークンの使用量と額を見せる画面。データは castlist の API（読むだけ）から読む。

見方は 3 つで、段ごとに順に足す（[画面](screen.md)）。今は骨で、画面は `/` の 1 枚に、見方の名を並べた上の帯と、作りかけの字だけを出す。起こし方は [動かす](run.md)、版の出し方は [release を出す](release.md)、作り方は [開発](development.md) にある。

- 画面は egui で書き、WebAssembly にしてブラウザで動かす。
- サーバー（`token-usage-view-server`）は、画面の file を配り、`/healthz` に答える。castlist に聞いて画面の形にした物を返す道（`/api/…`）は、見方を足す段で足す（[画面が読む API](api.md)）。画面は、同じ源の `/api/…` だけを読む。既定では `127.0.0.1` で待ち受け、host の中からだけ届く。
- データは持たない。鍵も token も持たない。
- license は MIT。
