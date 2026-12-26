# 変えたこと

版ごとに、画面と、読む先（castlist）の要る版と、動かし方（設定・image）が変わったかを書く。release の workflow は、tag の版の節（`## <版>`）が無いと何も出さない（`ci/check-release-version.sh`）。出す時に、下の「未公開」の節を `## <版>` にする。

## 未公開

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
