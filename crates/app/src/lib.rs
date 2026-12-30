//! token-usage-view の画面（egui）。WebAssembly にして、server が配る。
//!
//! AI のトークンの使用量とコストを見せる画面。見方は 3 つ（`/` の「概要」・`/paper` のレポート・`/observatory` の「負荷との比較」）を、
//! 段ごとに順に足した。画面（この crate）は概要（`/`。`/?session=<id>` で、そのセッションだけの概要）と「負荷との比較」
//! （`/observatory`）の 2 枚。レポートは server が HTML で返す。
//! - [`App`]: 画面の状態。HTTP を持たない（ブラウザの言葉と URL の引数も外から渡し、読みは [`Effect`] で頼む）。だから native の
//!   試験が、画面を見られる。
//! - `dashboard`: 「概要」。`chart`（コストの移りの図）・`shapes`（役割の印）・`parts`（小さい部品）を使う。
//! - `observatory`: 「負荷との比較」（コスト・トークン・host の load・セッションの帯を、同じ時間の軸で重ねる）。
//! - `remote`: server から読む物 1 つの、頼みと答え。
//! - [`theme`] は、色と、egui の見た目の決まり（暗い地だけ）。[`i18n`] は、字の言葉（日本語と英語。`locales/*/main.ftl`）。
//! - `web`（wasm の時だけ）: ブラウザの入口。JavaScript（`boot.js`）が呼ぶ `WebHandle`。
mod app;
mod chart;
mod dashboard;
pub mod i18n;
mod observatory;
mod parts;
mod remote;
mod shapes;
pub mod theme;
#[cfg(target_arch = "wasm32")]
mod web;

pub use app::{App, Effect, Status};
pub use i18n::Lang;
pub use remote::{Failure, Fetch};
