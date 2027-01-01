# 変えたこと

バージョンごとに、画面と、読む先（castlist）の要るバージョンと、動かし方（設定・image）が変わったかを書く。release の workflow は、tag のバージョンの節（`## <バージョン>`）が無いと何も出さない（`ci/check-release-version.sh`）。出す時に、下の「未公開」の節を `## <バージョン>` にする。

## 未公開

## 0.3.4

画面の「班」を「プロジェクト」に替えた版です（2026-12-31）。

- **画面の字**: 「班」を「プロジェクト」に替えました（英語は Team → Project）。概要と負荷との比較の上の行の札の見出し、レポートの期間とプロジェクトの link の見出し、セッションの画面の頭の字です。中身（ラベル `tpm.project` の folder の終わりの名）と、URL の引数 `project`・API の path・答えの形は変わりません。
- 読む先（castlist・Prometheus）の要る版と、動かし方（設定・image）は変わりません。

## 0.3.3

画面の「額」を「コスト」に替えた版です（2026-12-31）。

- **画面の字**: 「額」を「コスト」に替えました（日本語だけ。英語は前から Cost です）。概要の札・図・表、レポートの見出し・図・表、負荷との比較の図と右の板の字です（「額の移り」→「コストの移り」、「額の内訳」→「コストの内訳」、「額の大きい物だけ」→「コストの高い物だけ」など）。数の出し方と、API の path・答えの形は変わりません。
- 読む先（castlist・Prometheus）の要る版と、動かし方（設定・image）は変わりません。

## 0.3.2

3 つの見方の名を、中身のわかる名に替えた版です（2026-12-30）。

- **見方の名**: 「夜の計器盤」を「概要」に、「紙面」を「レポート」に、「観測台」を「負荷との比較」に替えました（英語は Night dashboard → Overview、Paper → Report、Observatory → Load comparison）。上の帯・レポートの題・「← 概要へ戻る」・レポートを出せない時の見出しの字も合わせました。URL（`/`・`/paper`・`/observatory`）と API の path・答えの形は変わりません。
- 読む先（castlist・Prometheus）の要る版と、動かし方（設定・image）は変わりません。

## 0.3.1

紙面の直しです（2026-12-27）。

- **紙面**: 表の行の名（役割など）を折らないようにしていたため、長い名の在る表が横に広がり、額の列が隣の表に重なっていました。名は前のとおり折り返します（0.2.0 から）。
- 読む先（castlist・Prometheus）の要る版と、動かし方（設定・image）は変わりません。

## 0.3.0

3 つ目の見方「観測台」を足した版です（2026-12-27）。

- **観測台**（`/observatory`）: 夜の計器盤と同じ画面の 2 枚目です。額の移り（1 時間あたり）・トークンの移り（1 分あたり）・host の load（1 分）の線・セッションの帯（始まりから終わり）を、上から同じ時間の軸で重ねます。図の上で左右に動かすと、どの段も同じ時刻を指し、右の板にその時刻の束ねの額・トークン・load と、その束ねに行の在ったセッション（束ねの中の額の大きい順と、その額）を出します。期間と班の札は夜の計器盤と同じです（[画面](https://uraitakahito.github.io/token-usage-view/screen.html)）。
- **上の帯**: 観測台の「準備中」を外しました。夜の計器盤・紙面・観測台の間を、今の引数のまま行き来できます（観測台へは `session` を外します）。紙面の帯の観測台も link にしました。
- **API**: `GET /api/observatory` を足しました（使用量を時刻で束ねた額とトークン・セッションの帯・load の点を 1 つの答えで。時刻は UTC の秒）。load を読めない時は、その節だけを訳にして 200 で返します（[画面が読む API](https://uraitakahito.github.io/token-usage-view/api.html)）。
- **動かし方**: 設定 `TOKEN_USAGE_VIEW_PROMETHEUS_URL`（host の負荷の Prometheus の HTTP API の聞く先）を足しました。既定は無く、無ければ観測台の load の段に訳を出します。この版に上げる時は、`container run` に `-e TOKEN_USAGE_VIEW_PROMETHEUS_URL=http://machine-metrics.box:9090` を足します（[動かす](https://uraitakahito.github.io/token-usage-view/run.html)）。起きた時の記録の行に `prometheus=` を足しました。読む先（castlist）の要る版と image は変わりません。

## 0.2.0

2 つ目の見方「紙面」を足した版です（2026-12-27）。

- **紙面**（`/paper`）: 2 つ目の見方です。server が HTML と SVG で組む頁で（wasm も script も使いません）、字を選んで写せ、印刷できます。明るい紙の地に、大きな額の字（期間の合計）・トークンの内訳・額の流れ（model → 役割 → 課題 の帯の図）・役割ごと・課題ごと・model ごと・セッションごとの表を出します。引数は `/api/usage` と同じで、同じ答えから描くので、数は夜の計器盤と揃います。引数の誤りと castlist に聞けない時は、訳の頁を出します。言葉は `Accept-Language` で決めます（[画面](https://uraitakahito.github.io/token-usage-view/screen.html)）。
- **上の帯**: 夜の計器盤の「紙面（準備中）」を外し、押すと今の引数のまま紙面へ移ります。紙面の帯からも、引数のまま夜の計器盤へ戻れます。観測台は準備中のままです。
- **API**: `/api/usage` の答えの `tally` に `flows`（model・役割・課題の組ごとの額）を足しました。`GET /paper` を足しました（[画面が読む API](https://uraitakahito.github.io/token-usage-view/api.html)）。
- 読む先（castlist）の要る版と、動かし方（設定・image）は変わりません。

## 0.1.1

本物の castlist のラベルの形に合わせた直しです（2026-12-26）。

- **課題の名**: ラベル `tpm.subject` だけでなく、`tpm.key` の親（`CAPTURE-475.staff` → `CAPTURE-475`）と名の決まりからも読みます（セッションの相関図と同じ決まり）。課題をまたぐ役割（tpm・director・auditor・devops-engineer）と人のセッションは課題を持ちません。これまで開発者のセッションの課題が「（無し）」になっていました。課題の Key は大小をそろえて束ね（名から読む `ai-118` とラベルの `AI-118` は 1 つ）、ラベルの綴りで見せます。課題ごと・セッションの表・セッションの画面の頭がみなこの決まりです。役割も、ラベルが無ければ名から読みます。
- **班の名**: 班の札と答えの `tally.projects[].name` は、ラベル `tpm.project`（folder の path）の終わりの名（`ai`・`web-capture`）にします。終わりの名が重なる班は path のままです。引数 `project` は、この名か path を受けます。答えの `tally.projects[]` に `path`、セッションの頭に `project`・`role`・`subject` を足しました（[画面が読む API](https://uraitakahito.github.io/token-usage-view/api.html)）。
- 読む先（castlist）の要る版と、動かし方（設定・image）は変わりません。

## 0.1.0

初めの版です（2026-12-26）。AI（Claude Code・Codex CLI）のトークンの使用量と額を見せる画面です。別の画面のサーバーが `/usage/` に出している使用量の画面を、見た目と中身を作り直して移しました（前の画面との互換は持ちません）。データは castlist の API から読むだけで、データも鍵も token も持ちません。

- **画面**: 夜の計器盤（`/`）。期間（24 時間・7 日・30 日）と班の切り替え、札 4 枚（額・トークン・cache 読みの割合・セッションとリクエスト。前の期間との差）、model ごとに重ねた額の移り、役割ごと（役割の形と色）・課題ごと・セッションごと（トークンの内訳の帯と、押すと額の内訳）、長い入力の割増。`/?session=<id>` で、そのセッションだけの計器盤と文脈の伸びの図（時ごとの最大の total input tokens・要約の時刻・自動の圧縮の窓・長い入力の割増の境）。前の期間との差は、今の期間の過ぎた分と同じ長さで比べます。上の帯に 3 つの見方の名を並べ、紙面と観測台は「準備中」です。暗い地だけで、字は日本語と英語（ブラウザの言葉で決める）（[画面](https://uraitakahito.github.io/token-usage-view/screen.html)）。
- **server**: 画面の file を配り、読むだけの API を持ちます: `GET /healthz`（版と、埋め込んだ画面が build した物か）・`/api/usage`（引数 `period`・`from`・`to`・`project`・`session`。`session` は小文字の UUID だけ）（[画面が読む API](https://uraitakahito.github.io/token-usage-view/api.html)）。答えは控えません。`Host` が `127.0.0.1`・`localhost` でない要求と、`GET`・`HEAD` のほかの要求は断ります。
- **読む先**: castlist 6.4.0 以上（`ListUsage`（額の内訳の欄・`sessionId` の絞り）・`GetSession`（ラベル・出来事））。`Host: 127.0.0.1` を付けて聞きます。額の内訳・長い入力の割増の欄の無い前の行も読めます。
- **動かし方**: image は `ghcr.io/uraitakahito/token-usage-view:v0.1.0`（と `:latest`。arm64）。container の名は `token-usage-view`、口は host の `127.0.0.1:8822` → 中の 8822 で、host の `127.0.0.1` だけに出します。設定は `TOKEN_USAGE_VIEW_CASTLIST_URL`（聞く先）。起こし方は本の「[動かす](https://uraitakahito.github.io/token-usage-view/run.html)」。許しの文は image の `/licenses` に入っています。
