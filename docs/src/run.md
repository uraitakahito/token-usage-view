# 起動と運用

Apple Container（`container` CLI）で、release の image を動かします。host（token-usage-view を動かす環境）の `127.0.0.1` だけに出し、LAN にもインターネットにも開きません。

| 物 | 値 |
|---|---|
| image | `ghcr.io/uraitakahito/token-usage-view:latest`（いちばん新しいバージョン。バージョンごとの名 `ghcr.io/uraitakahito/token-usage-view:v<version>` も在り、release に digest があります。arm64） |
| container | `token-usage-view`（`127.0.0.1:8822` → 中の 8822。メモリは Apple Container の下限の 200 MiB、CPU は 1） |
| URL | host のブラウザから `http://127.0.0.1:8822/`（画面） |
| data | 無い（DB も volume も持たない。鍵も token も持たない） |
| 記録 | `container logs token-usage-view`（起きた時の行・止める合図・断った要求の行） |

## 設定

設定は環境変数 3 つです。起きる時に 1 度読み、形が違えば、訳を出して起きません。空の値は、書かないのと同じです。

| 名 | 中身 | 既定 |
|---|---|---|
| `TOKEN_USAGE_VIEW_LISTEN` | 待ち受ける所。port を `0` にすると、空いた port を OS が選び、起きた時の記録の行に出る | `127.0.0.1:8822`（image の中では `0.0.0.0:8822`。image の既定のままでよい） |
| `TOKEN_USAGE_VIEW_CASTLIST_URL` | castlist の API の聞く先（AI の使用量の行）。`http://<host>:<port>` の形（host は英数字と `.`・`-`、port は 1〜65535。後ろの `/` 1 つは受ける。パス・`https://`・利用者の名は受けない）。画面が `/api/usage`・`/api/observatory` を読むたびに聞く（`ListUsage` と `GetSession`。読むだけ） | `http://127.0.0.1:8802`（container の外で動かす時だけ届く） |
| `TOKEN_USAGE_VIEW_PROMETHEUS_URL` | 「負荷との比較」の load を読む、host の負荷の Prometheus（machine-metrics）の HTTP API の聞く先。形は上と同じ。「負荷との比較」が `/api/observatory` を読むたびに `GET /api/v1/query_range` で `node_load1{job="node"}` を聞く（読むだけ） | 無い（load を読まない。「負荷との比較」の load の段に「設定されていません」の訳を出し、ほかの段は出す） |

- container の中の `127.0.0.1` は container 自身で、host の port には届きません。container で動かす時は、呼ぶ先の container の名で `TOKEN_USAGE_VIEW_CASTLIST_URL=http://castlist.box:8080`・`TOKEN_USAGE_VIEW_PROMETHEUS_URL=http://machine-metrics.box:9090`（container の中の Prometheus の口）と書きます（既定の network では、Apple Container の DNS が domain `box` の名を答えます。domain の付かない名では届きません）。
- container の外（手元で試す時）から host の負荷の Prometheus を読むなら、host に出した口 `TOKEN_USAGE_VIEW_PROMETHEUS_URL=http://127.0.0.1:8810` です。

## 起動する

初めて作る時の 2 行です。もう `token-usage-view` の container が在る時は打ちません（名と口がぶつかって止まります）。止まっているだけなら下の「停止・再起動」の `container start`、バージョンを替えるなら「アップデート」です。`container system start` の後に打ちます。

```sh
container image pull ghcr.io/uraitakahito/token-usage-view:latest
container run -d --name token-usage-view -p 127.0.0.1:8822:8822 -m 200M -c 1 -e TOKEN_USAGE_VIEW_CASTLIST_URL=http://castlist.box:8080 -e TOKEN_USAGE_VIEW_PROMETHEUS_URL=http://machine-metrics.box:9090 ghcr.io/uraitakahito/token-usage-view:latest
```

`latest` は、いちばん新しいバージョン（rc でない）を指す名で、バージョンを出すたびに、release の workflow が終わった時に替わります。バージョンを決めて起こすなら、`latest` を `v<version>`（例 `v0.1.0`）に替えて打ちます。起こしたバージョンは「動作確認」の 2 の `version` で見ます。

- castlist・Prometheus より先に起こしてもかまいません（起きる時には聞きません。画面が読む時に聞き、聞けなかった所にだけ訳を出します）。

> [!WARNING]
> `-p` には必ず `127.0.0.1:` を書きます。`-p 8822:8822` と書くと LAN に開きます。

## 停止・再起動

```sh
container stop token-usage-view
container start token-usage-view
```

- host を起こし直すと止まったままになります。`container system start` の後に `container start token-usage-view` を打ち、「動作確認」をします。

<!-- 前の見出し「バージョンを上げる」へのリンク（出した release の文に在る）の着く所。消さない。 -->
<div id="バージョンを上げる"></div>

## アップデート

新しいバージョンは、GitHub の [release](https://github.com/uraitakahito/token-usage-view/releases) に出ます。data を持たないので、写しも移行も要りません。止めてから起こすまでの間は、画面が開けません。

1. 今のバージョンを見る: `curl -fsS http://127.0.0.1:8822/healthz` の `version`。
2. [CHANGELOG.md](https://github.com/uraitakahito/token-usage-view/blob/main/CHANGELOG.md) の、今のバージョンより後から上げるバージョンまでの節を読みます。各節の「動かし方」の行に、そのバージョンに上げる時に替える物（image・設定・container の名・口）を書いてあります。替える物があれば、5 の命令をそれに合わせます。
3. image を取り、digest を見ます:

   ```sh
   container image pull ghcr.io/uraitakahito/token-usage-view:latest
   container image inspect ghcr.io/uraitakahito/token-usage-view:latest | grep -o '"digest" *: *"sha256:[0-9a-f]*"'   # release の digest がこの中にあるか
   ```

   上げるバージョンを決めて取るなら、`latest` を `v<version>` に替えます（5 も同じ字にします）。release の digest は、`container image inspect` の `variants` の中の `digest` に出ます（`container image list` に出る digest は、Apple Container が付ける別の値です）。無ければ、起こしません。
4. 止めて消します:

   ```sh
   container stop token-usage-view
   container delete token-usage-view
   ```

5. 新しいバージョンで、「起動する」の `container run` を打ちます（3 で `v<version>` を取ったなら、末尾の `latest` も同じ字に替えます）。
6. 「動作確認」の 1〜5 をします。2 の `version` が上げたバージョンなら、上がっています。
7. 開いたままのブラウザの画面を読み込み直します。

## 前のバージョンに戻す

前のバージョンで、「アップデート」の 3〜7 をします（data を持たないので、戻す物はありません）。3 と 5 の `latest` は戻す先のバージョン `v<version>` に替えます（`latest` はいちばん新しいバージョンを指すので、前のバージョンになりません）。

## 動作確認

1. `container list` で `token-usage-view` が `running`。
2. `curl -fsS http://127.0.0.1:8822/healthz` が `{"now":"…","status":"ok","version":"<version>","web":"built"}` の中身を返す（`version` が起こしたバージョン。**`web` が `built`**: 埋め込んだ画面が build した物。`placeholder` なら、画面の入っていない image）。これは token-usage-view 自身が生きているかで、castlist には聞きません。
3. `lsof -nP -iTCP:8822 -sTCP:LISTEN` が `127.0.0.1:8822` だけを出す（`*:` で始まる行があれば LAN に開いている）。
4. ブラウザで `http://127.0.0.1:8822/` を開き、上の帯に「token-usage-view」とバージョンと 3 つの見方の名、その下に「概要」（期間とプロジェクトの札・札 4 枚・コストの移り・役割ごと・セッションごと）が出る。castlist に聞けなければ、その訳と「読み直す」が出る。出ない時は、`container logs token-usage-view` を読みます。頭の行は `token-usage-view <version> listen=0.0.0.0:8822 castlist=http://castlist.box:8080 prometheus=http://machine-metrics.box:9090` です（Prometheus の設定が無ければ `prometheus=-`）。
5. ブラウザで `http://127.0.0.1:8822/observatory` を開き、「負荷との比較」の load の段に線が出る（「load を読めません」の訳が出れば、`TOKEN_USAGE_VIEW_PROMETHEUS_URL` と Prometheus の container を見る）。

## 決まり

- **出すのは host の `127.0.0.1` だけ**: `-p` には必ず `127.0.0.1:` を書きます（上の「起動する」の注意）。container の中では `0.0.0.0:8822` で待ち受けますが、外へ出すのは host の `127.0.0.1:8822` だけです。
- **公開する写しは、作り物のデータから**: 本・README・PR に載せる画面の写しは、ブラウザの試験の偽の castlist（`e2e/stub.mjs`）に向けた画面から撮ります。動かしている castlist に向けた画面は、セッションの名やコストが出るので、公開する所に載せません。偽の相手は `cd e2e && STUB_LISTEN=127.0.0.1:18802 node stub.mjs` で起こし、下の「手元で試す」の命令に `TOKEN_USAGE_VIEW_CASTLIST_URL=http://127.0.0.1:18802` を足して向けます。

## 手元で試す

手元で試す時は、port `18822` で起こします（`8822` は、動かしているサービスの port）。

```sh
ci/build-web.sh   # 画面を WebAssembly にして、サーバーが埋め込む置き場（crates/server/web/）に置く
TOKEN_USAGE_VIEW_LISTEN=127.0.0.1:18822 cargo run --bin token-usage-view-server
```

ブラウザで `http://127.0.0.1:18822/` を開くと、画面が出ます（既定の聞く先は、動かしている castlist の port です。公開する写しを撮る時は、上の「決まり」のとおり偽の相手に向けます。偽の相手は Prometheus の `query_range` にも答えるので、`TOKEN_USAGE_VIEW_PROMETHEUS_URL` も同じ所に向けます）。止めるのは Ctrl-C です。

`ci/build-web.sh` を流さずに起こすと、画面の代わりの物が埋め込まれ、ブラウザには「画面を起こせません」の字が出ます。`/healthz` の `web` の欄で、どちらかが分かります（`built` か `placeholder`）。

```sh
curl -s http://127.0.0.1:18822/healthz
# {"now":"…","status":"ok","version":"0.1.0","web":"built"}
```

起きた時の記録の行には、バージョン・待ち受ける所・聞く先が出ます。

```text
token-usage-view 0.1.0 listen=127.0.0.1:18822 castlist=http://127.0.0.1:8802 prometheus=-
```
