# token-usage-view

AI（Claude Code・Codex CLI）のトークンの使用量と額を見せる画面。見方は 3 つ: 夜の計器盤（`/`）・Web の紙面（`/paper`）・観測台（`/observatory`。host の負荷と重ねる）。データは castlist の API（観測台は machine-metrics の Prometheus も）から読む。作りかけです。

A screen that shows token usage and cost of AI coding agents (Claude Code and Codex CLI) in three views: a night dashboard (`/`), a web paper (`/paper`) and an observatory that overlays machine load (`/observatory`). It reads its data from the castlist API (and, for the observatory, the machine-metrics Prometheus). Work in progress.
