# 画面の字（日本語）。英語の字は ../en/main.ftl に、同じ鍵で置く（tests/locales.rs が、鍵と変数の名を突き合わせる）。
# 引数（{ $名 }）は画面が埋める。鍵のうち、upstream- で始まる物は、server が答えに書く訳の鍵。

# 画面の頭
version = 版 { $version }

# 見方（上の帯）
view-dashboard = 夜の計器盤
view-paper = 紙面
view-observatory = 観測台
view-soon = { $view }（準備中）

# 本文
skeleton = 使用量の画面（作りかけ）

# 並べる字の区切り
list-separator = ・

# 呼ぶ先を読めない（server が答えに書く訳）
upstream-slow = 時間内に答えがありません
upstream-unreachable = つながりません
upstream-unreadable = 答えを読めません
upstream-returned = { $status } が返りました
upstream-next-page = 続きを断られました（{ $detail }）
upstream-rejected = { $service } が断りました: { $detail }
upstream-failed = { $service } に聞けません（{ $why }）。少し待ってから読み直してください
