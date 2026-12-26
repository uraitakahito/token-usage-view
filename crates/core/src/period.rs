//! 期間。時刻は UNIX のミリ秒。
//!
//! - 計器盤の期間は 3 つ（[`Period`]。24 時間・7 日・30 日）。期間の終わりは、今の時刻を時の境に切り上げた時刻（[`window`]）。
//! - 引数 `from`・`to` で、期間を直に決めることもできる（[`custom`]。[`MAX_DAYS`] 日まで。castlist の ListUsage の上限）。
//! - 前の同じ長さの期間（[`previous`]）は、期間のすぐ前。
//! - 図の刻み（[`step`]）は、3 日までは 1 時間、それより長ければ 1 日（日本の日の境）。
use serde::{Deserialize, Serialize};

/// 1 時間（ミリ秒）。
pub const HOUR: i64 = 3_600_000;
/// 1 日（ミリ秒）。
pub const DAY: i64 = 24 * HOUR;
/// 直に決める期間の、いちばん長い日数（castlist の ListUsage が 1 度に受ける長さ）。
pub const MAX_DAYS: i64 = 31;

/// 期間（`from <= 時刻 < to`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Window {
    pub from: i64,
    pub to: i64,
}

impl Window {
    /// 長さ（ミリ秒）。
    pub fn length(self) -> i64 {
        self.to - self.from
    }

    /// 時刻 `at` が期間の内か。
    pub fn contains(self, at: i64) -> bool {
        self.from <= at && at < self.to
    }
}

/// 計器盤の期間。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Period {
    /// 24 時間（既定）。
    #[default]
    #[serde(rename = "24h")]
    Day,
    /// 7 日。
    #[serde(rename = "7d")]
    Week,
    /// 30 日。
    #[serde(rename = "30d")]
    Month,
}

impl Period {
    /// どれも（画面の並びの順）。
    pub const ALL: [Self; 3] = [Self::Day, Self::Week, Self::Month];

    /// URL の引数の字（`24h`・`7d`・`30d`）。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Day => "24h",
            Self::Week => "7d",
            Self::Month => "30d",
        }
    }

    /// URL の引数の字から。
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|period| period.as_str() == text)
    }

    /// 長さ（ミリ秒）。
    pub fn length(self) -> i64 {
        match self {
            Self::Day => DAY,
            Self::Week => 7 * DAY,
            Self::Month => 30 * DAY,
        }
    }
}

/// 期間 `period` の、今（`now`）までの窓。終わりは `now` を時の境に切り上げた時刻（`now` が境なら `now`）。
pub fn window(period: Period, now: i64) -> Window {
    let to = now + (HOUR - now.rem_euclid(HOUR)) % HOUR;
    Window {
        from: to - period.length(),
        to,
    }
}

/// 直に決めた期間にできない訳。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Misfit {
    /// `to` が `from` より後でない。
    NotAfter,
    /// [`MAX_DAYS`] 日より長い。
    TooLong,
}

/// 直に決めた期間（`from <= 時刻 < to`）。
pub fn custom(from: i64, to: i64) -> Result<Window, Misfit> {
    if to <= from {
        return Err(Misfit::NotAfter);
    }
    if to - from > MAX_DAYS * DAY {
        return Err(Misfit::TooLong);
    }
    Ok(Window { from, to })
}

/// 前の同じ長さの期間。
pub fn previous(window: Window) -> Window {
    Window {
        from: window.from - window.length(),
        to: window.from,
    }
}

/// 図の刻みの長さ（3 日までは 1 時間、それより長ければ 1 日）。
pub fn step(window: Window) -> i64 {
    if window.length() <= 3 * DAY {
        HOUR
    } else {
        DAY
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::parse;

    fn at(text: &str) -> i64 {
        parse(text).unwrap()
    }

    #[test]
    fn 窓の終わりは今を時の境に切り上げた時刻() {
        let now = at("2026-12-26T10:20:00Z");
        let w = window(Period::Day, now);
        assert_eq!(w.to, at("2026-12-26T11:00:00Z"));
        assert_eq!(w.from, at("2026-12-25T11:00:00Z"));
        // 境ちょうどなら、そのまま。
        let w = window(Period::Week, at("2026-12-26T10:00:00Z"));
        assert_eq!(w.to, at("2026-12-26T10:00:00Z"));
        assert_eq!(w.length(), 7 * DAY);
        assert_eq!(window(Period::Month, now).length(), 30 * DAY);
    }

    #[test]
    fn 期間の字と_前の期間と_刻み() {
        for period in Period::ALL {
            assert_eq!(Period::parse(period.as_str()), Some(period));
        }
        assert_eq!(Period::parse("1y"), None);
        let w = Window { from: 100, to: 300 };
        assert_eq!(
            previous(w),
            Window {
                from: -100,
                to: 100
            }
        );
        assert!(w.contains(100) && w.contains(299) && !w.contains(300));
        assert_eq!(
            step(Window {
                from: 0,
                to: 3 * DAY
            }),
            HOUR
        );
        assert_eq!(
            step(Window {
                from: 0,
                to: 3 * DAY + 1
            }),
            DAY
        );
    }

    #[test]
    fn 直に決めた期間は_後で_31_日まで() {
        assert_eq!(custom(0, 0), Err(Misfit::NotAfter));
        assert_eq!(custom(0, MAX_DAYS * DAY + 1), Err(Misfit::TooLong));
        assert_eq!(
            custom(0, MAX_DAYS * DAY),
            Ok(Window {
                from: 0,
                to: MAX_DAYS * DAY
            })
        );
    }
}
