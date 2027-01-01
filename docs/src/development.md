# 開発

## 道具

Rust は `rustup` で入れる（Homebrew の `rust` は `rust-toolchain.toml` を読まない）。バージョンは `rust-toolchain.toml` が決め、この repo の中で `cargo` を打つと、そのバージョンと、画面を WebAssembly にする時の target（`wasm32-unknown-unknown`）が入って使われる。

Rust のバージョンを上げる時は、`Containerfile` の build の段の image（`rust:<バージョン>-alpine`）の tag と digest も一緒に替える。この image は、Docker Hub でなく ECR Public（`public.ecr.aws/docker/library/rust`。Docker の公式の image の写し）から取る。digest は `docker buildx imagetools inspect public.ecr.aws/docker/library/rust:<バージョン>-alpine` の `Digest`。CI と release は、ECR Public が送り元の IP の月の上限（login 無しで 500 GB。GitHub の runner は IP を共用する）で断った時と、取り直しを使い切った時に、同じ digest を予備の `mirror.gcr.io/library/rust`（Google の、Docker Hub の公式の image の写し）から取って build する（`ci/pull-image.sh --build-args`）。予備は写し（cache）で、古い digest やまだ写していない digest を持たないことがあるので、替えたら `docker buildx imagetools inspect mirror.gcr.io/library/rust@<digest>` が同じ digest を返すかも見る。

CI の job `advisories` の cargo-deny は、release の binary をバージョンと checksum で固定して置く。上げる時は `.github/workflows/ci.yml` の `CARGO_DENY_VERSION` と `CARGO_DENY_SHA256` を一緒に替える（checksum は、[cargo-deny の release](https://github.com/EmbarkStudios/cargo-deny/releases) に付いている `…-x86_64-unknown-linux-musl.tar.gz.sha256` の値）。

依存の crate は、公開から 2 日たっていないバージョンを新しく選ばない（`.cargo/config.toml`。`Cargo.lock` にあるバージョンは、そのまま使う）。

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --target wasm32-unknown-unknown -p token-usage-view-app -- -D warnings   # wasm の時だけ build する code（ブラウザの入口）
cargo test --locked              # 画面（wasm）は build せず、代わりの物を埋め込んだ server で流す
cargo test --locked -p castlist_client   # 定義から作った呼ぶ側の crate の、定義の例から作った試験
ci/gen.sh --check                # 取った定義が digest と合い、定義（model/）から作り直した crate が入れてある物と同じか（下の「呼ぶ先の定義」）
ci/check-wording.sh              # repo の字に、1 台の環境や人の手元を指す言い方と、コンピューターを指す「機械」と、ほかの道具の名が無いか
ci/test-check-wording.sh         # 上の見張りが、悪い例を当てるか
ci/test-docs-only.sh             # PR が文書だけを変えたかの判じ（ci/docs-only.sh。CI の job changes が使う）の試験
ci/test-docs-build.sh --with-mdbook   # 本の作りの検査（ci/docs-build.sh）の試験（偽の mdbook と、本物の mdbook で欠けた本の写し）
ci/test-pull-image.sh            # image の取りのやり直し（ci/pull-image.sh）の試験（偽の docker で打つ）
ci/test-push-image.sh            # release の image の置きのやり直し（ci/push-image.sh）の試験（偽の docker で打つ）
cargo deny --workspace check advisories licenses   # 依存の弱点と license（cargo-deny が要る。CI の job advisories）
ci/build-web.sh                  # 画面を WebAssembly にして、server が埋め込む置き場に置く
(cd e2e && pnpm install --frozen-lockfile && pnpm test)   # 画面のブラウザの試験（下の「ブラウザの試験」。先に ci/build-web.sh）
ci/docs-build.sh                 # この本を作る（mdbook build docs。ERROR・WARN の行が出たら落とす）
shellcheck ci/*.sh               # ci/ の script の書き方
```

## 置き場所

| 所 | 中身 |
|---|---|
| `crates/server/` | server（package `token-usage-view`・binary `token-usage-view-server`）。`src/config.rs` 設定・`src/guard.rs` アクセス制御（時間切れも）・`src/errors.rs` 断る答えの形と字・`src/lib.rs` パス（`/healthz` と、層の重ね方）と設定の既定・`src/usage.rs` 画面が読む道 `/api/usage`・`src/params.rs` その引数・`src/paper.rs` と `src/paper/` レポート `/paper`（同じ答えから HTML を組む。`flow.rs` コストの流れの図・`words.rs` 字の言葉。画面の `locales/` の訳の file を埋め込む）・`src/observatory.rs` 「負荷との比較」の道 `/api/observatory`・`src/upstream.rs` と `src/upstream/` 呼ぶ先（`castlist.rs` は castlist の `ListUsage`・`GetSession` で、Host は `127.0.0.1` にして送る。`prometheus.rs` は host の負荷の Prometheus の `query_range` で、送る問いの字は決めた物だけ）に聞く所・`src/web.rs` 画面を配るパス・`src/licenses.rs` 許しの文のパス（`/licenses/<名>`）・`build.rs` build した画面（無ければ代わりの物）を埋め込む支度 |
| `crates/server/web-src/` | 画面の入口の HTML・style・起こす script・tab の印（`index.html`・`app.css`・`boot.js`・`favicon.svg`）と、レポートの style（`paper.css`。レポートの CSP は inline の style を許さないので、色と大きさはみなここ）。inline の script・`<style>` は書かない（CSP が断る。要素の `style` 属性だけは、eframe 0.38 が文字の入力の要素などの位置を書くので許す。egui・eframe のバージョンを上げた時は、ブラウザの試験の「CSP の違反は 0」で、要る許しが増えていないかを見る） |
| `crates/server/web/` | build した画面（`screen.js`・`screen_bg.wasm`）。`ci/build-web.sh` が置く。**git には入れない** |
| `crates/app/` | 画面（package `token-usage-view-app`。egui）。`src/lib.rs` 入口・`src/app.rs` 画面の状態と頼み（読む・URL を替える）・`src/dashboard.rs` 「概要」・`src/observatory.rs` 「負荷との比較」（同じ時間の軸で重ねる 4 つの段と右の板）・`src/chart.rs` コストの移りの図・`src/shapes.rs` 役割の印・`src/parts.rs` 小さい部品・`src/remote.rs` server から読む物・`src/theme.rs` 色（暗い地だけ）・`src/i18n.rs` 字の言葉（`locales/ja/main.ftl`・`locales/en/main.ftl` を埋め込む。Fluent）・`src/web.rs` ブラウザの入口（wasm の時だけ。`/api/…` を読む・履歴・`data-` の欄）。native でも build・test でき（`tests/` は egui_kittest で部品を名で引く）、eframe・wasm-bindgen は wasm の時だけの依存 |
| `crates/core/` | 芯（package `token-usage-view-core`）。画面の名とバージョン・節ごとの成否・訳の鍵と値・誤りの答えの本文と、数・期間・時刻・URL の引数の字の書き方と、`/api/usage` の答えの型と使用量の行をまとめる計算・`/api/observatory` の答えの型と時刻の束ね・点の間の決め（`src/observatory.rs`）（`src/usage/`。`summary.rs` 全体・model・役割・課題・セッション、`long.rs` 長い入力の割増、`labels.rs` ラベルから役割・課題・プロジェクトを読む決まり、`context.rs` 文脈の伸びの図）。画面を持たず、async でもない。server と画面の両方が使う（wasm でも build する。呼ぶ側の crate には依らない） |
| `crates/castlist-client/` | castlist を呼ぶ側の crate（package `castlist_client`）。`model/` の定義から `ci/gen.sh` が作った物で、**手で直さない**。server が使う |
| `model/` | 呼ぶ先の定義（Smithy）。`castlist/` は、castlist の release の tag の `model/model/` から取った物（`ci/gen.sh` が digest で固める）、`smithy-build.json` は呼ぶ側の crate だけを作る設定、`smithy-lock.json` は生成器とその依存の jar の一覧（`ci/gen.sh --lock` が書く） |
| `e2e/` | 画面のブラウザの試験（Playwright。下の「ブラウザの試験」）。`stub.mjs` 偽の castlist と偽の Prometheus・`tests/` 試験 |
| `ci/` | CI と手元で流す script（下の表） |
| `docs/` | この本（mdBook） |

## ブラウザの試験

`e2e/` は、画面を本物のブラウザ（Playwright の Chromium）で開く試験です。偽の castlist と偽の Prometheus（どちらも `e2e/stub.mjs`）と、同じ commit の `token-usage-view-server` を、それぞれ `127.0.0.1:0` で起こし、起きた行の `listen=` から port を読んで向けます（`e2e/playwright.config.ts`。server の `TOKEN_USAGE_VIEW_CASTLIST_URL` と `TOKEN_USAGE_VIEW_PROMETHEUS_URL` を、どちらも偽の相手に向ける）。Node のバージョンは `e2e/.node-version`、依存は `e2e/pnpm-lock.yaml` のとおりで、公開から 2 日たっていないバージョンは入れません（`e2e/pnpm-workspace.yaml`）。

- 見る物: 開くと console の誤りと CSP の違反が無く、画面が起き（`data-state` が `ready`）、題が `token-usage-view`・ブラウザの言葉が `data-lang` に出る・`/healthz` の `web` が `built`。概要（`/`・`/?period=7d&project=ai`）とセッションの画面（`/?session=<id>`）は、画面が読んだ `/api/usage` の答えと、`data-view`（`dashboard`・`session`）・`data-usage`（`loading`・`ready`・`failed`）を見ます。プロジェクトの名（folder の終わりの名）と課題の読み方（`tpm.key` の親・課題をまたぐ役割）も見ます。セッションの画面は、自動の圧縮の窓・要約の時刻・文脈の伸びの図の分も見ます。知らない引数と、形の違うセッションの id は 400 で、`data-usage` が `failed`。画面は canvas 1 枚なので、`document.body` の `data-` の欄を読みます。レポート（`/paper`）は DOM を読みます: 大きな字のコストが `/api/usage` の合計と同じ・字を選べる・script が無い・印刷の形で帯を隠す・帯の link が引数を引き継ぐ・知らない引数は 400 の訳の頁。負荷との比較（`/observatory`）は、レポートの帯の link から入り、`data-view`（`observatory`）・`data-usage`・`data-load`（load の節の `ready`・`failed`）と、画面が読んだ `/api/observatory` の答え（点の間と束ね・load の点・プロジェクトで絞ったセッション）を見ます。`/api/observatory` が `session` を 400 で断ることも見ます。
- `stub.mjs` は、castlist の `ListUsage`（作り物のセッション 8 つの行。ラベルは本物の形: プロジェクトは folder の path、開発者は `tpm.subject` を持たず `tpm.key` が課題、Staff は `<課題>.staff` の Key、tpm などは課題をまたぐ Key。窓が 3 日までなら 1 時間ごと、より長ければ 6 時間ごと。`sessionId` で絞った問いは 1 時間ごと。`maxResults` ごとにページを分ける。最大の total input tokens は要約から要約まで伸びる）と `GetSession`（直近 31 日の要約の出来事。ai-118-swe.1 だけが自動の圧縮の窓のラベル（200,000）を持つ。無い id は 404 `NotFound`）に、定義の形で答えます（`/healthz` にも答える）。Prometheus の `GET /api/v1/query_range` にも、`node_load1{job="node"}` の問いだけに、日本の昼に高く夜に低い作り物の load で答えます（ほかの問いの字は 400）。行の時刻は問いの窓から作り、コストは時刻から決まるので、前の期間との差も出ます。
- 公開の文書・README・PR に載せる写しは、e2e の作り物の相手（`e2e/stub.mjs`）から撮る。本物の相手の repo の名を写さない。
- 起こす server は、既定では `cargo build` してから `target/debug/token-usage-view-server` を使います。`TOKEN_USAGE_VIEW_E2E_SERVER` で binary を、`TOKEN_USAGE_VIEW_E2E_CHANNEL` で入っているブラウザ（`chrome` など）を指せます。Chromium は `pnpm exec playwright install --only-shell chromium` で入れます。

## ci/ の script

| file | 中身 |
|---|---|
| `build-web.sh` | 画面を WebAssembly にして `crates/server/web/` に置く。wasm-bindgen の CLI は、`Cargo.lock` のバージョンの release の binary を、表の digest と突き合わせて取る |
| `check-wording.sh`・`test-check-wording.sh` | 字の見張りと、その試験 |
| `docs-build.sh`・`test-docs-build.sh` | この本を `mdbook build docs` で作り、ERROR・WARN の行が出たら落とす（mdbook は `\{{#include …}}` の先が無くても exit 0 で終わる。SUMMARY.md の章の file が無い時は、`book.toml` の `create-missing = false` で mdbook が落ちる）と、その試験 |
| `docs-only.sh`・`test-docs-only.sh` | PR が文書（`README.md` と `docs/` の下）だけを変えたかの判じと、その試験 |
| `pull-image.sh`・`test-pull-image.sh` | `Containerfile` の元の image と、release で置いた image を、digest で取る（取り損ねたら、取りだけをやり直す。元の image は、ECR Public が断ったら予備から取る）と、その試験 |
| `check-image.sh`・`check-licenses.sh`・`scan-binary.sh`・`image-contents.txt`・`strings-deny.txt`・`strings-allow.txt` | 出す image に入ってよい物だけが入っているか（中身の一覧・設定・許しの文の一覧・秘密の走査） |
| `smoke-image.sh` | image が空の image の中で起き、画面を配り、断るべき物を断り、止める合図で 0 で終わり、起こし直せるか（手元で流す時は、ほかの試しと口が重ならないよう、空いている口を `SMOKE_PORT` で渡す） |
| `gen.sh` | 定義を呼ぶ先の tag から取り直し（digest で見る）、呼ぶ側の crate（`crates/castlist-client/`）を作り直す。`--check` は取りに行かずに、入れてある定義を digest で見て、作り直した crate を入れてある物と比べる。`--lock` は `model/smithy-lock.json` を作り直す |
| `upstream.env` | 定義を取った castlist のバージョン（`CASTLIST_VERSION`。tag は `v<バージョン>`）。`gen.sh` が読む |
| `check-release-version.sh`・`test-check-release-version.sh` | tag のバージョンが、`Cargo.toml` のバージョンと `CHANGELOG.md` の節（`## <バージョン>`）と合うか（release の workflow が使う）と、その試験 |
| `is-newest-release.sh`・`test-is-newest-release.sh` | その tag が、rc でないバージョンのうちいちばん新しいか（`latest` を付けるかの判じ）と、その試験 |
| `check-image-absent.sh`・`test-check-image-absent.sh` | そのバージョンの image がまだ registry に無いか（同じバージョンを 2 度置かない）と、その試験 |
| `push-image.sh`・`test-push-image.sh` | release の image を registry に置く（ghcr.io が「unknown blob」などで断ったら、置くだけをやり直す）と、その試験 |

## CI が流す job

| job | 中身 |
|---|---|
| `changes` | PR が文書だけを変えたかを判じる。文書だけなら、`web`・`e2e`・`image`・`advisories` を飛ばす |
| `test` | fmt・clippy（native と wasm）・`cargo test`（と、呼ぶ側の crate の試験）・字の見張り・ci の script の試験 |
| `model` | 取った定義が digest と合い、定義から作り直した crate が入れてある物と同じか（`ci/gen.sh --check`） |
| `web` | 画面を build し、それを埋め込んだ server の試験を流す（`/healthz` の `web` が `built`） |
| `e2e` | arm64 の runner で、画面を build し、それを埋め込んだ server（debug）を、偽の castlist（`e2e/stub.mjs`）に向けて起こし、Chromium で画面の試験を流す（落ちたら、報告と写しを残す） |
| `image` | arm64 の runner で `Containerfile` から image を作り、`ci/check-image.sh` と `ci/smoke-image.sh` で見る。元の image は `ci/pull-image.sh` で先に取る（ECR Public から。断られたら予備の `mirror.gcr.io` から。Docker Hub からは取らない） |
| `advisories` | cargo-deny で、依存の弱点と license を見る（PR ごとと、週に 1 度） |

release の tag（`v*`）では `release.yml` が image を置き、release を作る（手順は [release を出す](release.md)）。

この本は `docs.yml` が `ci/docs-build.sh` で作る（PR と main では作れるかと、欠けた本で落ちるかを見るだけ。release の tag と手動の起動で GitHub Pages に出す）。

## 呼ぶ先の定義

token-usage-view は自分の定義を持たず、castlist の定義（Smithy）から作った呼ぶ側の crate で読みます（server が呼ぶ。画面はブラウザから同じ源の `/api` だけを読む）。

- 定義（`model/castlist/`）は、castlist の release の tag（バージョンは `ci/upstream.env`）の `model/model/` の file を、1 byte も変えずに取った物です。file ごとの digest は `ci/gen.sh` の `PINS` に固めてあり、`ci/gen.sh --check` は取りに行かずに、入れてある file を digest で見ます。固めた file のほかの物が folder に在っても落ちます。
- 生成した crate（`crates/castlist-client/`）は repo に入れ、**手で直さない**。workspace の member ですが、既定の命令（`default-members`）の外で、clippy は掛けません（server の crate が引くと `cargo clippy` も見るので、`ci/gen.sh` が `lib.rs` の頭に `#![allow(clippy::all)]` を足します）。fmt は `ci/gen.sh` が `rust-toolchain.toml` の rustfmt で整えた物を、`cargo fmt --all --check` が見ます。
- `ci/gen.sh` は、作った crate の `Cargo.toml` の既定の features から TLS の client（`rustls`・`default-https-client`）を外し、`publish = false` を足します（呼ぶのは `http://` だけ。HTTP の client は server が渡す）。
- 生成器のバージョンは `model/smithy-build.json`（Maven の物）と `ci/gen.sh`（Smithy の CLI と digest）に書きます（Smithy の CLI はバージョンと digest を固めて取る・Maven の物は公開から 2 日たった物だけ・jar は `model/smithy-lock.json` の一覧と sha1 で取る）。`ci/gen.sh` が要る物: `curl`・`unzip`・`jq`・`shasum` か（`sha256sum` と `sha1sum`）・`rustfmt`。
- 定義の注には、呼ぶ先の文書の字（ほかの道具の名など）が入るので、`model/castlist/` と、作った crate は、字の見張り（`ci/check-wording.sh`）の外に置きます。

### 呼ぶ先のバージョンを上げる時

1. `ci/upstream.env` の `CASTLIST_VERSION` を替える。
2. その tag の `model/model/` の file の sha256 を取り、`ci/gen.sh` の `PINS` の digest を替える（file が増えた・減った時は、行も合わせる）。
3. `ci/gen.sh` を流す（tag から定義を取り直し、digest を見て、crate を作り直す）。取った定義と作り直した crate を、同じ commit に入れる。呼ぶ先の生成器のバージョン（`model/smithy-build.json`）が替わっていれば、ここの `model/smithy-build.json` も合わせ、`ci/gen.sh --lock` で一覧を作り直す。
4. `cargo test --locked` と `cargo test --locked -p castlist_client` を流し、PR を出す。
