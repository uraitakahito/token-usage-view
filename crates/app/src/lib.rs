//! token-usage-view の画面（egui）。WebAssembly にして、server が配る。
//!
//! AI のトークンの使用量と額を見せる画面。見方は 3 つ（`/` の夜の計器盤・`/paper` の紙面・`/observatory` の観測台）を、
//! 段ごとに順に足した。画面（この crate）は夜の計器盤（`/`。`/?session=<id>` で、そのセッションだけの計器盤）と観測台
//! （`/observatory`）の 2 枚。紙面は server が HTML で返す。
//! - [`App`]: 画面の状態。HTTP を持たない（ブラウザの言葉と URL の引数も外から渡し、読みは [`Effect`] で頼む）。だから native の
//!   試験が、画面を見られる。
//! - `dashboard`: 夜の計器盤。`chart`（額の移りの図）・`shapes`（役割の印）・`parts`（小さい部品）を使う。
//! - `observatory`: 観測台（額・トークン・host の load・セッションの帯を、同じ時間の軸で重ねる）。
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
