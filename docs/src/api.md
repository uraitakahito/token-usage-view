# 画面が読む API

画面は、ブラウザから同じ源の `/api/…` だけを読む（CSP の `connect-src 'self'`）。castlist には server が聞き、画面の形にして返す。どの道も `GET` だけで、アクセス制御の層（`Host` が `127.0.0.1`・`localhost` でない要求を断る・時間切れは 5 秒、など）を通る。答えは控えない（聞かれるたびに castlist に聞き直す）。

| 道 | 中身 |
|---|---|
| `GET /api/usage` | 使用量（夜の計器盤と、セッションの画面）。下の節 |
| `GET /paper` | 紙面（HTML）。引数は `/api/usage` と同じ。下の「紙面の道」 |
| `GET /healthz` | token-usage-view 自身が生きているか（版・今の時刻・埋め込んだ画面が build した物か）。castlist には聞かない |
| `GET /licenses/<名>` | 画面と一緒に配る物の許しの文 |

## `GET /api/usage`

castlist の使用量の行（`ListUsage`）を期間の内でみな引き（ページをたどる。50 ページ・5 万行まで）、まとめて返す。画面の URL の引数を、そのまま渡す。

| 引数 | 中身 | 既定 |
|---|---|---|
| `period` | 期間の長さ: `24h`・`7d`・`30d`。期間の終わりは、今を時の境に切り上げた時刻 | `24h`（`session` を付けた時は `30d`） |
| `from`・`to` | 期間を直に決める（RFC 3339 の時刻。2 つとも付ける。`from <= toAt < to`。31 日まで）。`period` とは重ねない | 無い |
| `project` | 班で絞る。値は班の見せる名（答えの `tally.projects[].name`。ラベル `tpm.project` の path の、folder の終わりの名）か、path そのもの。終わりの名が重なる班が在れば、終わりの名ではそのみなに当たる（候補の名は path になるので、画面の札は path を渡す）。castlist には渡さず、引いた行を server が絞る（絞っても班の候補は減らない）。答えの `project` は、受けた値のまま | 無い（みな） |
| `session` | castlist のセッションの id（小文字の UUID。castlist の定義の `SessionId` の形。違えば castlist に聞かずに 400）。そのセッションの行だけ（castlist の `ListUsage` の `sessionId`）を読み、頭（名・ラベル・model・effort・CLI・自動の圧縮の窓・要約の時刻）を castlist の `GetSession` で引く | 無い（計器盤） |

- 計器盤（`session` の無い時）は、前の期間の行も並べて聞き、全体の数（`previous`）だけを返す。前の期間は、期間の長さだけ前へずらし、今の期間の過ぎた所と同じだけで切る（始まり = 期間の始まり − 長さ、終わり = 今 − 長さ。期間の終わりは時の境に切り上げた時刻で、まだ来ていない時間を含むため。過ぎ切った期間を `from`・`to` で決めた時は、すぐ前の同じ長さ）。前の期間を聞けなくても、その所だけを訳にして 200 で返す。セッションの画面と、まだ始まっていない期間（`from` が今より後。前の期間の長さが 0 になる）では聞かず、`previous` は `null`。
- セッションの頭を引けなくても（castlist に無い id は訳 `session-unknown`）、行は返す。
- 期間の行を聞けなければ、下の「誤りの答え」（503 `Unavailable`。castlist が引数を断れば 400 `ValidationException`）。

### 答え

```json
{
  "window": {"from": 1798196400000, "to": 1798282800000},
  "period": "24h",
  "step": 3600000,
  "asOf": 1798282320000,
  "read": 192,
  "cut": null,
  "project": null,
  "session": null,
  "previous": {"state": "ready", "data": {"window": {"from": 1798110000000, "to": 1798195920000}, "total": {…}, "cut": null}},
  "context": null,
  "tally": {
    "projects": [{"name": "ai", "path": "/work/projects/ai", "sessions": 5}],
    "total": {"sessions": 8, "requests": 335, "cost": 19060000, "tokens": {"input": …, "cacheRead": …, "cacheWrite5m": …, "cacheWrite1h": …, "output": …}},
    "costs": {"cost": 19060000, "parts": {"input": …, "output": …, "cacheRead": …, "cacheWrite5m": …, "cacheWrite1h": …}, "unsplit": …},
    "models": [{"name": "claude-opus-5-5", "cost": 13000000}, {"name": null, "cost": 10000}],
    "spans": [{"from": 1798196400000, "to": 1798200000000, "costs": [520000, 0]}],
    "roles": [{"name": "software-engineer", "sessions": 3, "requests": 190, "cost": 10750000, "tokens": {…}}],
    "subjects": [{"name": "AI-118", "sessions": 2, "requests": 120, "cost": 7180000, "tokens": {…}}],
    "sessions": [{"id": "…", "name": "ai-118-swe.1", "role": "software-engineer", "subject": "AI-118", "model": "claude-opus-5-5", "effort": "high", "requests": 88, "tokens": {…}, "costs": {…}}],
    "flows": [{"model": "claude-opus-5-5", "role": "software-engineer", "subject": "AI-118", "cost": 6400000}],
    "long": {"models": [{"model": "claude-haiku-5-5", "threshold": 100000, "terms": "haiku", "requests": 30, "over": 4, "straddle": 0, "extra": 250000, "extraPartial": false, "peak": 112000}], "unknown": [], "banded": true}
  }
}
```

- 時刻は UNIX のミリ秒、額は 100 万分の 1 ドル、トークンは数。
- `period` は、`from`・`to` で直に決めた時は `null`。`step` は図の刻みの長さ（3 日までは 1 時間、より長ければ 1 日。1 日の刻みは日本の日の 0 時に揃え、初めと終わりの刻みは期間で切る）。
- `read` は読んだ行の数（班で絞る前）、`cut` は途中で止めた訳（`rows` 行が多すぎた・`time` 時間内に読み切れなかった。止めれば数は小さめ）。
- `session` は、セッションの画面の時だけ `{"state": "ready", "data": {"id", "name", "labels": [[鍵, 値], …], "model", "effort", "cli", "project", "role", "subject", "window", "compactions"}}` か `{"state": "failed", "data": <訳>}`。
  - `project`・`role`・`subject`: 班の見せる名（folder の終わりの名）・役割・課題。下の「役割と課題の決まり」で読む（人（`kind` が `human`）のセッションは課題を持たない）。
  - `window`: 自動の圧縮の窓 `{"tokens", "set"}`。Claude Code（`cli` が `claude`）のセッションだけ。ラベル `tpm.compact-window`（トークンの数）が在れば `set` が `true`、無い・読めなければ既定の 400,000 の推し（`set` が `false`）。
  - `compactions`: 期間の内の要約（castlist の出来事 `compacted`）`[{"at", "tokens": [前, 後] | null}]`（時刻の順）。前と後のトークンの数は、出来事の詳しい記録の `preTokens`・`postTokens`。
- `context` は、セッションの画面の時だけ、文脈の伸びの図の分 `{"peaks": [{"at", "tokens"}], "line": {"model", "tokens", "terms"} | null, "hours": [時刻]}`（計器盤では `null`）。
  - `peaks`: 時ごとの、main の API リクエスト（subagent の行は数えない）のいちばん大きい total input tokens（castlist の行の `peakTotalInputTokens`。`at` は時の初め。行の無い時は入れない）。
  - `line`: 長い入力の割増の境（境の在る model の行が在る時。行の `longThresholdTokens` を表の値より先に）。`hours`: 割増のリクエストの在った時。
- `tally`（期間の内で、班で絞った行。期間は行の `toAt` で決める）:
  - `total`: 行のあるセッションの数・リクエストの数・額・トークンの内訳（入力・cache の読み・cache の書き 5 分と 1 時間・出力）。cache の読みの割合は、画面が `cacheRead ÷（input + cacheRead + cacheWrite5m + cacheWrite1h）` で出す。
  - `costs`: 額の内訳。castlist の行の額の内訳の 5 つの欄（`inputCostMicroUsd` ほか。任意の欄）が 5 つとも在る行は `parts` に足し、無い行の額は `unsplit` に入れる（`parts` の和と `unsplit` で `cost`）。
  - `models`・`spans`: model ごとの額の移り。model は額の大きい順に 5 つまで、ほかは `name` の無い「ほか」に束ねる。`spans[].costs` は `models` の順。
  - `projects`: 班の候補（期間の内に行のあるセッションの、ラベル `tpm.project` の path ごと。セッションの多い順）。`name` は folder の終わりの名（`/work/projects/ai` → `ai`）で、ほかの班と終わりの名が重なる班は path。`path` はラベルの値。
  - `roles`・`subjects`: 役割ごと・課題ごと（額の大きい順。読めないセッションは `name` が `null`）。下の「役割と課題の決まり」で読む。
  - `sessions`: セッションごと（額の大きい順）。`model` は額のいちばん大きい model、`effort` はいちばん後の行の effort。
  - `flows`: 額の流れ。行の model（「ほか」に束ねない）・役割・課題の組ごとの額（額の大きい順。役割と課題は `roles`・`subjects` と同じ決まりで、読めなければ `null`）。和は `total.cost`。紙面の帯の図が使う。
  - `long`: 長い入力の割増。castlist の行の `longRequestCount`・`longExtraCostMicroUsd`・`longThresholdTokens` の在る行は、その数を足す。無い行は、記録の段（25,000 tokens 刻みの `buckets`）から、model ごとの境と倍の表で数える（`banded` が `true`。近い値）。境をまたぐ段のリクエストは `straddle`、倍が欄ごとに違う model の余分は出せない（`extra` が `null`）。表にも無く欄も無い model は `unknown`。

### 役割と課題の決まり

セッションの相関図の筋と同じ決まり。空の値のラベルは、無いのと同じ。

- 役割: ラベル `tpm.role`。無ければ名の決まり `<Key>-<役>.<番号>`（役の略 `swe`・`staff`・`lead`・`sustaining`・`devops`・`audit`・`tpm`）から。
- 課題: ラベル `tpm.subject` → ラベル `tpm.key` の親（メンバーの Key `CAPTURE-475.staff` は `CAPTURE-475`。`.` の後が英小文字・数字・`-` だけの時に切る）→ 名の決まりの `<Key>`、の順。ただし課題をまたぐ役割（`tpm`・`director`・`auditor`・`devops-engineer`）と、人のセッション（`GetSession` の `kind` が `human`。`ListUsage` の行のセッションは種類を持たないので、頭だけ）は課題を持たない。
- 課題の Key は、大小をそろえて束ねる（名の決まりから読む `ai-118` とラベルの `AI-118` は 1 つの課題）。見せる綴りは、ラベルから取った綴りを名から読んだ綴りより先に使う（`subjects[].name` とセッションの `subject` が同じ綴りになる）。

### 引数の誤り

400 `ValidationException` で、訳の鍵は次のとおり（castlist には聞かない）。

| 鍵 | 訳 |
|---|---|
| `params-unknown` | 知らない名の引数 |
| `params-once` | 同じ名の引数が 2 つ |
| `params-period` | `period` が `24h`・`7d`・`30d` のどれでもない |
| `params-session` | `session` が castlist のセッションの id（小文字の UUID）の形でない |
| `params-time` | `from`・`to` が RFC 3339 の時刻でない |
| `params-window` | `from` と `to` の片方だけ・`period` と重ねた |
| `period-not-after` | `to` が `from` より後でない |
| `period-too-long` | 31 日より長い |

## 紙面の道（`GET /paper`）

紙面の HTML（[画面](screen.md#紙面paper)）。引数と、castlist への問いは `/api/usage` と同じで、同じ答え（上の形）から組む。答えは控えない。

- 言葉は、`Accept-Language` の初めの言葉が `ja` で始まれば日本語、ほかは英語（無ければ英語）。字は画面と同じ訳の file から引く。答えに `Vary: Accept-Language` と `Cache-Control: no-store` を付ける。
- 引数の誤りと castlist に聞けない時は、`/api/usage` と同じ状態（400・503 など）と header `X-Amzn-Errortype` の型の名で、訳を HTML で返す。
- CSP は、ほかの画面より狭い `default-src 'none'; style-src 'self'; img-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'`（script を許さない。style は server の配る `/paper.css` だけで、inline の `<style>` も `style` 属性も許さない）。

## 誤りの答え

画面が読む道が断る時は、header `X-Amzn-Errortype` に型の名を付け、本文を `{"message":…,"why":…}` にする。`why` は訳の鍵と値で、画面が選んだ言語で組む。`message` は `curl` や記録で読むための字（鍵と値を並べた物）。

```json
{"message":"upstream-failed (service: castlist; why: upstream-slow)","why":{"key":"upstream-failed","values":{"service":"castlist","why":{"key":"upstream-slow"}}}}
```

アクセス制御の層が断る答え（`Host` が違う・時間切れ など）は、`{"message":…,"code":…,"values":{…}}` の形。
