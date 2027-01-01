# token-usage-view

AI（Claude Code・Codex CLI）のトークンの使用量とコストを見せる画面。データは castlist の API から読む（「負荷との比較」は machine-metrics の Prometheus も）。課題は AI-118。作りは four-keys-view を雛形に写した。

## 作り

- `crates/server`: 画面を配る server（package `token-usage-view`・binary `token-usage-view-server`）。アクセス制御・`/healthz`・画面の file・`/licenses/`・画面が読む道 `/api/usage`（`src/usage.rs`。castlist の `ListUsage`・`GetSession` を `src/upstream/castlist.rs` で読む）・レポート `/paper`（`src/paper.rs`。同じ答えから HTML と SVG を組む。字は app の `locales/` を引く）・「負荷との比較」の道 `/api/observatory`（`src/observatory.rs`。使用量の行と、host の負荷の Prometheus の `node_load1` を `src/upstream/prometheus.rs` で読む）。data も鍵も token も持たない。
- `crates/core`: server と画面の両方が使う物（名とバージョン・訳の鍵と値・節ごとの成否・誤りの答えの本文・数と時刻と URL の引数の字・`/api/usage` の答えの型と使用量をまとめる計算 `src/usage/`・`/api/observatory` の答えの型と時刻の束ね・点の間の決め `src/observatory.rs`）。HTTP・時計・file に触れない。wasm でも build する。
- `crates/app`: 画面（egui を WebAssembly にして server が配る。「概要」 `src/dashboard.rs` と「負荷との比較」 `src/observatory.rs` の 2 枚を path で選ぶ）。暗い地だけ。字は `locales/{ja,en}/main.ftl`。
- `crates/castlist-client`: castlist の定義（`model/castlist/`）から `ci/gen.sh` が作った crate。手で直さない。
- 設定は `TOKEN_USAGE_VIEW_LISTEN`（既定 `127.0.0.1:8822`）・`TOKEN_USAGE_VIEW_CASTLIST_URL`（既定 `http://127.0.0.1:8802`）・`TOKEN_USAGE_VIEW_PROMETHEUS_URL`（既定は無し＝load を読まない。動かす所では `http://machine-metrics.box:9090`、container の外からは `http://127.0.0.1:8810`）だけ。

## 3 つの見方と段

- 見方: 概要（`/`）・レポート（`/paper`）・負荷との比較（`/observatory`。host の負荷と重ねる）。上の帯に 3 つの名を並べ、どれも今の引数のまま行き来できる（「負荷との比較」へは `session` を外す）。
- 段: 骨 → 案 1（「概要」）→ lightboard の使用量の画面を外す → 案 3（レポート）→ 案 2（今。「負荷との比較」）。案 2 の「CPU 負荷の高い試しの枠」の帯は、読む API が無いので作っていない。段ごとに、要る物（読む道・部品・試験）をその段で足す。先の段の物を先に置かない。例外: castlist を呼ぶ所（`src/upstream.rs`・`src/upstream/castlist.rs`）と誤りの答え（`src/errors.rs`）は、雛形から写す手間を省くため骨の段に先に置いた（案 1 の段で使い始め、`#[expect(dead_code)]` は外した）。

## 決まり

- push は `roster push`。worktree は `../token-usage-view-worktrees/<branch の / を - に>` に置く。
- macOS の runner は使わない。
- action は commit の SHA で、image は digest で留める。image は Docker Hub でなく ECR Public か quay.io から取る（CI と release の元の image だけ、ECR Public が断った時と取り直しを使い切った時に、同じ digest を `mirror.gcr.io` から取る。`ci/pull-image.sh --build-args`）。
- 共有の環境（動かしている `token-usage-view` の container）は、メンバーが勝手に起こす・止めない（`.claude/roles/config.jsonc` の `infra`）。手元で試す口は、TPM が分けた帯（AI-118 は `18860`〜`18869`）から取り、動かしている口（`8822`）と重ならない物にする。docs と `ci/smoke-image.sh` の既定の `18822` は例なので、手元では帯の口を `TOKEN_USAGE_VIEW_LISTEN`・`SMOKE_PORT` で渡す。
- 公開する写し（本・README・PR）は、`e2e/stub.mjs` の作り物の相手に向けた画面から撮る。
- repo の字に、ほかの道具の名と、コンピューターを指す「機械」を書かない（`ci/check-wording.sh`。この file と `.claude/` は見ない）。
