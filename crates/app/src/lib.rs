//! token-usage-view の画面（egui）。WebAssembly にして、server が配る。
//!
//! AI のトークンの使用量と額を見せる画面。見方は 3 つ（`/` の夜の計器盤・`/paper` の紙面・`/observatory` の観測台）を、
//! 段ごとに順に足す。今は骨で、`/` に、見方の名を並べた上の帯と、作りかけの字だけを出す。
//! - [`App`]: 画面の状態。HTTP を持たない（ブラウザの言葉も外から渡す）。だから native の試験が、画面を見られる。
//! - [`theme`] は、色と、egui の見た目の決まり（暗い地だけ）。[`i18n`] は、字の言葉（日本語と英語。`locales/*/main.ftl`）。
//! - `web`（wasm の時だけ）: ブラウザの入口。JavaScript（`boot.js`）が呼ぶ `WebHandle`。
mod app;
pub mod i18n;
pub mod theme;
#[cfg(target_arch = "wasm32")]
mod web;

pub use app::{App, Status};
pub use i18n::Lang;
