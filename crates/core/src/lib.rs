//! token-usage-view の芯: 答えの型と、純な計算。server と画面（`crates/app`）の両方が使う。
//!
//! ここには、native でも WebAssembly でも build できる物だけを置く（HTTP・時計・file には触れない。今の時刻は、呼ぶ側が渡す）。
//!
//! - [`section`]・[`text`]・[`problem`]: 節ごとの成否・画面に出す字（訳の鍵と値）・誤りの答えの本文。
//! - [`usage`]: `GET /api/usage` の答えと、使用量の行をまとめる計算（全体・model ごとのコストの移り・役割・課題・セッション・長い入力の割増）。
//! - [`observatory`]: `GET /api/observatory` の答え（「負荷との比較」）と、時刻の束ね・load の点の間の決め。
//! - [`clock`]・[`number`]・[`period`]・[`query`]: 時刻・数の字・期間（24 時間・7 日・30 日と、前の期間・図の刻み）・URL の引数。

pub mod clock;
pub mod number;
pub mod observatory;
pub mod period;
pub mod problem;
pub mod query;
pub mod section;
pub mod text;
pub mod usage;

/// 製品の名（画面の題・記録の行に出す字）。
pub const NAME: &str = "token-usage-view";

/// バージョン（workspace の `Cargo.toml` の `version`）。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 名とバージョン() {
        assert_eq!(NAME, "token-usage-view");
        // バージョンは `<数>.<数>.<数>` の形。
        let parts: Vec<&str> = VERSION.split('.').collect();
        assert_eq!(parts.len(), 3, "{VERSION}");
        assert!(
            parts
                .iter()
                .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())),
            "{VERSION}"
        );
    }
}
