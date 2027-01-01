# 画面の字（日本語）。英語の字は ../en/main.ftl に、同じ鍵で置く（tests/locales.rs が、鍵と変数の名を突き合わせる）。
# 引数（{ $名 }）は画面が埋める。レポート（/paper）の字も、server がこの file から引く。鍵のうち、upstream-・params-・period-・session-unknown・internal-error・load-unset は、server が答えに書く訳の鍵。

# 画面の頭
version = バージョン { $version }

# 見方（上の帯）
view-dashboard = 概要
view-paper = レポート
view-observatory = 負荷との比較

# 「負荷との比較」（/observatory）
obs-about = 負荷との比較の図（コスト・トークン・load・セッション { $sessions } 個）
obs-grain = コストとトークンは { $bin }ごと・load は { $step }ごと（UTC の境で揃える）
grain-seconds = { $n } 秒
grain-minutes = { $n } 分
grain-hours = { $n } 時間
obs-cost = コスト（1 時間あたり）
obs-tokens = トークン（1 分あたり）
obs-load = load（1 分）
obs-load-source = host の負荷の Prometheus（node_load1）
obs-load-top = 最大 { $load }
obs-load-empty = この期間に load の点はありません
obs-load-failed = load を読めません（{ $why }）
obs-sessions = セッション（行の始まりから終わり）
obs-more = コストの高い物だけ。ほか { $n } セッション
obs-rate-cost = { $cost }/時
obs-rate-tokens = { $tokens }/分
obs-at = { $time } のあたり
obs-overlap = この束ねに行の在ったセッション
obs-overlap-none = この束ねに行の在ったセッションはありません
obs-hint = 図の上で左右に動かすと、どの段も同じ時刻を指す
load-unset = Prometheus の聞く先が設定されていません（TOKEN_USAGE_VIEW_PROMETHEUS_URL）

# 上の行（期間とプロジェクト）
filter-period = 期間
filter-project = プロジェクト
project-all = みな
period-24h = 24 時間
period-7d = 7 日
period-30d = 30 日
period-chosen = 選んだ期間
period-custom = { $from } – { $to }
back = ← 概要へ戻る

# 読んだ物の注
loading = 読み込み中
reload = 読み直す
as-of = { $time } までの行（castlist が読み始めた時刻）
cut-rows = 行が多く、{ $read } 行で読むのを止めました（数は小さめに出ます）
cut-time = 時間内に読み切れず、{ $read } 行で止めました（数は小さめに出ます）
previous-cut = 前の期間は途中までしか読めていません（差は大きめに出ます）

# 札
card-cost = コスト（{ $period }）
card-tokens = トークン
card-cache = cache 読みの割合
card-cache-tokens = { $tokens } トークン
card-sessions = セッション・リクエスト
card-per-request = 1 リクエスト { $cost }
change = 前の期間より { $change }
change-points = 前より { $change } pt
change-none = 前の期間は 0
change-unread = 前の期間を読めません

# コストの移り
chart-title = コストの移り（model は明暗と斜線で分ける・{ $step }）
step-hour = 1 時間
step-day = 1 日
chart-empty = この期間に行はありません
chart-peak = 峰 { $cost }/{ $per }
per-hour = 時
per-day = 日
model-other = ほか

# 役割・課題・セッション
roles-title = 役割ごと
subjects-title = 課題ごと
sessions-title = セッションごと（押すとコストの内訳）
none = （無し）
more-rows = ほか { $n } 件
col-session = セッション
col-subject = 課題
col-model = model · effort
col-tokens = 入力 / cache 読み / cache 書き / 出力
col-cost = コスト
token-input = 入力
token-cache-read = cache 読み
token-cache-write = cache 書き
token-output = 出力
part-cache-write-5m = cache 書き（5 分）
part-cache-write-1h = cache 書き（1 時間）
part-unsplit = 内訳の無い行 { $cost }
session-requests = { $requests } リクエスト・計 { $cost }
session-open = このセッションだけを見る

# セッションの画面
session-title = セッション { $name }
session-model = model { $model } · effort { $effort }
session-place = プロジェクト { $project } · 役割 { $role } · 課題 { $subject }
cli = CLI { $cli }
session-unread = セッションの名とラベルを読めません（{ $why }）

# 文脈の伸び（セッションの画面）
context-title = 文脈の伸び（時ごとの、いちばん大きい total input tokens）
context-largest = いちばん大きい { $tokens } tokens・要約 { $count } 回
context-about = 文脈の伸びの図（いちばん大きい { $tokens } tokens）
context-empty = 期間に、main の API リクエストが無い
context-window = 自動の圧縮の窓 { $tokens }
context-window-default = 自動の圧縮の窓 { $tokens }（既定の推し）
context-line = 割増の境 { $tokens }（{ $model }）
context-keys = 青い線: 時ごとのいちばん大きい total input tokens（赤く太い所は、割増のリクエストの在った時）・縦の破線: 要約・赤い線: 自動の圧縮の窓・黄の破線: 長い入力の割増の境
context-keys-unwindowed = 青い線: 時ごとのいちばん大きい total input tokens（赤く太い所は、割増のリクエストの在った時）・縦の破線: 要約・黄の破線: 長い入力の割増の境（自動の圧縮の窓は Claude Code のセッションだけ）
context-compacted = 要約 { $before } → { $after } tokens
context-compacted-plain = 要約

# 長い入力の割増
long-title = 長い入力の割増
long-empty = 割増のかかる model の行はありません
long-threshold = 境 { $tokens } tokens
long-over = 越えた回 { $over } / { $requests } リクエスト
long-extra = 余分 { $extra }
long-extra-partial = 余分 { $extra } 以上（出せない行がある）
long-extra-unknown = 余分は出せません（倍が欄ごとに違う）
long-straddle = ほか { $n } 回は境をまたぐ段（越えたか分からない）
long-near = 最大は境まであと { $tokens } tokens
long-terms-haiku = 100,000 tokens を越えると、どの欄も 5 倍
long-terms-astra = 272,000 tokens を越えると、入力と cache が 2 倍・出力が 1.5 倍
long-banded = 前の行は、記録の段（25,000 tokens 刻み）から数えた近い値
long-unknown = 割増の分からない model: { $models }

# レポート（/paper。server が HTML で組む字）
paper-summary = { $tokens } トークン · { $sessions } セッション · { $requests } リクエスト
paper-breakdown = トークンの内訳
paper-share = { $value }（{ $share }）
paper-flow-title = コストの流れ: model → 役割 → 課題
paper-models-title = model ごと
paper-sessions-title = セッションごと
paper-col-role = 役割
paper-col-model = model
paper-col-sessions = セッション
paper-col-requests = リクエスト
paper-col-share = 割合
paper-failed = レポートを表示できません

# 並べる字の区切り
list-separator = ・

# server に届かない（画面が書く訳）
server-unreachable = server に届きません
server-returned = server が { $status } を返しました
server-unreadable = server の答えを読めません

# 引数の誤り（server が答えに書く訳）
params-unknown = 知らない引数 { $name }（受けるのは { $known }）
params-once = 引数 { $name } は 1 つだけ
params-time = 引数 { $name } は RFC 3339 の時刻
params-period = 引数 period は { $known } のどれか
params-session = 引数 session の { $id } は、castlist のセッションの id（小文字の UUID）の形でない
params-window = 期間は period か、from と to の 2 つで決める（重ねない）
period-not-after = to は from より後にする
period-too-long = 期間は { $days } 日まで
session-unknown = castlist にそのセッションはありません
internal-error = server の中で失敗しました

# 呼ぶ先を読めない（server が答えに書く訳）
upstream-slow = 時間内に答えがありません
upstream-unreachable = つながりません
upstream-unreadable = 答えを読めません
upstream-returned = { $status } が返りました
upstream-next-page = 続きを断られました（{ $detail }）
upstream-rejected = { $service } が断りました: { $detail }
upstream-failed = { $service } に聞けません（{ $why }）。少し待ってから読み直してください
