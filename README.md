# token-usage-view

AI（Claude Code・Codex CLI）のトークンの使用量とコストを見せる画面。見方は 3 つ: 概要（`/`）・Web のレポート（`/paper`）・負荷との比較（`/observatory`。host の負荷と重ねる）。データは castlist の API（「負荷との比較」は machine-metrics の Prometheus も）から読む。作りかけです。

A screen that shows token usage and cost of AI coding agents (Claude Code and Codex CLI) in three views: an overview (`/`), a web report (`/paper`) and a load comparison that overlays machine load (`/observatory`). It reads its data from the castlist API (and, for the load comparison, the machine-metrics Prometheus). Work in progress.
