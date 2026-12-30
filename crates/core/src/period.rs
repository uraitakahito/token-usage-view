//! 期間。時刻は UNIX のミリ秒。
//!
//! - 「概要」の期間は 3 つ（[`Period`]。24 時間・7 日・30 日）。期間の終わりは、今の時刻を時の境に切り上げた時刻（[`window`]）。
//! - 引数 `from`・`to` で、期間を直に決めることもできる（[`custom`]。[`MAX_DAYS`] 日まで。castlist の ListUsage の上限）。
//! - 前の期間（[`previous`]）は、期間のすぐ前の同じ長さを、今の期間の過ぎた分だけで切った物（まだ来ていない時間を比べない）。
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

/// 「概要」の期間。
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

/// 前の期間: 期間の長さだけ前へずらし、今の期間の過ぎた所（始まりから `now` まで）と同じだけで切る。今の期間の終わりは
/// 時の境に切り上げた時刻なので、まだ来ていない時間を含む。前の期間を丸ごと比べると、差が時の初めほど小さく出る。
/// 過ぎ切った期間（`now >= to`）は、すぐ前の同じ長さ。始まる前の期間（`now <= from`）は、長さ 0。
pub fn previous(window: Window, now: i64) -> Window {
    let length = window.length();
    let end = now.clamp(window.from, window.to);
    Window {
        from: window.from - length,
        to: end - length,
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
            previous(w, 300),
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

    #[test]
    fn 前の期間は今の期間の過ぎた分だけで切る() {
        // 時の途中（10:05）。今の期間は 11:00 までだが、過ぎたのは 10:05 まで。
        let now = at("2026-12-26T10:05:00Z");
        let w = window(Period::Day, now);
        let before = previous(w, now);
        assert_eq!(before.from, at("2026-12-24T11:00:00Z"));
        assert_eq!(before.to, at("2026-12-25T10:05:00Z"));
        // 過ぎ切った期間は、すぐ前の同じ長さ。
        let past = custom(at("2026-12-01T00:00:00Z"), at("2026-12-08T00:00:00Z")).unwrap();
        let before = previous(past, now);
        assert_eq!(before.from, at("2026-11-24T00:00:00Z"));
        assert_eq!(before.to, at("2026-12-01T00:00:00Z"));
        // 始まる前の期間は、長さ 0。
        let ahead = custom(at("2026-12-27T00:00:00Z"), at("2026-12-28T00:00:00Z")).unwrap();
        assert_eq!(previous(ahead, now).length(), 0);
    }
}
