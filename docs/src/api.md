# 画面が読む API

画面は、ブラウザから同じ源の `/api/…` だけを読む（CSP の `connect-src 'self'`）。castlist には server が聞き、画面の形にして返す。どの道も `GET` だけで、アクセス制御の層（`Host` が `127.0.0.1`・`localhost` でない要求を断る・時間切れは 5 秒、など）を通る。

今の段（骨）では、画面が読む道はまだ無い。見方を足す段で、道と答えの形をここに書く。castlist を呼ぶ所（`ListUsage`）と、下の誤りの答えの形は、server に先に置いてある。

| 道 | 中身 |
|---|---|
| `GET /healthz` | token-usage-view 自身が生きているか（版・今の時刻・埋め込んだ画面が build した物か）。castlist には聞かない |
| `GET /licenses/<名>` | 画面と一緒に配る物の許しの文 |

## 誤りの答え

画面が読む道が断る時は、header `X-Amzn-Errortype` に型の名を付け、本文を `{"message":…,"why":…}` にする。`why` は訳の鍵と値で、画面が選んだ言語で組む。`message` は `curl` や記録で読むための字（鍵と値を並べた物）。

```json
{"message":"upstream-failed (service: castlist; why: upstream-slow)","why":{"key":"upstream-failed","values":{"service":"castlist","why":{"key":"upstream-slow"}}}}
```

アクセス制御の層が断る答え（`Host` が違う・時間切れ など）は、`{"message":…,"code":…,"values":{…}}` の形。
