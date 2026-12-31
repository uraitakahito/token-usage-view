//! 負荷との比較（`/observatory`）: コスト・トークン・host の load・セッションの帯を、同じ時間の軸で重ねる見方の、答えの型と計算。
//!
//! - 時刻は、どれも UTC の UNIX の秒（`/api/usage` のミリ秒と違う。load を読む Prometheus の時刻に揃える）。
//! - load の点の間（[`step`]）は、期間の点が [`MAX_POINTS`] を越えない、いちばん短い [`STEPS`] の長さ（24 時間なら 60 秒）。
//! - コストとトークンの束ね（[`bin`]）は、[`STEPS`] のうち `step` の倍数で、束ねの数が [`MAX_BINS`] を越えない、いちばん短い長さ
//!   （24 時間なら 10 分）。束ねの境も load の点も、UNIX の秒の 0 からの `step` の倍数なので、束ねの境はどれも load の点に重なる。
//!   castlist の行は、区間の終わり（`toAt`）の時刻の束ねに入れる（`/api/usage` と同じ決まり）。
//! - セッションの帯は、期間の内の行の、区間の初め（`fromAt`）のいちばん早い時刻から、終わり（`toAt`）のいちばん遅い時刻まで。
//! - どれも純な計算（HTTP・時計に触れない。今の時刻は、呼ぶ側が渡す）。load の点は server が Prometheus から読んで入れる。
use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::period::{Period, Window};
use crate::section::Section;
use crate::usage::summary::{self, Choice};
use crate::usage::{Cut, Row, Session};

/// 画面が読む道。
pub const API: &str = "/api/observatory";
/// 画面の path（「概要」と同じ画面の 2 枚目）。
pub const PATH: &str = "/observatory";

/// load の点の数の上限（期間 1 つで）。
pub const MAX_POINTS: i64 = 2_000;
/// コストとトークンの束ねの数の上限（期間 1 つで）。
pub const MAX_BINS: i64 = 200;
/// 選ぶ長さ（秒）。どれも、host の負荷の Prometheus が値を取る間（15 秒）の倍数。
pub const STEPS: [i64; 12] = [
    60, 120, 300, 600, 900, 1_800, 3_600, 7_200, 10_800, 21_600, 43_200, 86_400,
];

/// 時刻の間（UNIX の秒。`from <= 時刻 < to`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    pub from: i64,
    pub to: i64,
}

impl Range {
    /// 期間（ミリ秒）を秒にする（初めは切り捨て、終わりは切り上げ。期間の内の時刻は、秒でも内に入る）。
    pub fn of(window: Window) -> Self {
        Self {
            from: window.from.div_euclid(1000),
            to: window.to.div_euclid(1000) + i64::from(window.to.rem_euclid(1000) > 0),
        }
    }

    /// 長さ（秒）。
    pub fn length(self) -> i64 {
        self.to - self.from
    }
}

/// load の点の間（秒）: 期間の点が [`MAX_POINTS`] を越えない、いちばん短い [`STEPS`] の長さ。
pub fn step(range: Range) -> i64 {
    STEPS
        .into_iter()
        .find(|step| range.length() / step < MAX_POINTS)
        .unwrap_or(STEPS[STEPS.len() - 1])
}

/// コストとトークンの束ねの長さ（秒）: [`STEPS`] のうち `step` の倍数で、束ねの数が [`MAX_BINS`] を越えない、いちばん短い長さ。
pub fn bin(range: Range, step: i64) -> i64 {
    STEPS
        .into_iter()
        .filter(|bin| bin % step == 0)
        .find(|bin| ceil_div(range.length(), *bin) < MAX_BINS)
        .unwrap_or(STEPS[STEPS.len() - 1])
}

/// 切り上げの割り算（`b` は正。i64 の div_ceil は安定していない）。
fn ceil_div(a: i64, b: i64) -> i64 {
    -(-a).div_euclid(b)
}

/// Prometheus に聞く点（`start` から `end` まで `step` ごと。どちらも `step` の倍数で、端を含む）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Samples {
    pub start: i64,
    pub end: i64,
    pub step: i64,
}

/// 期間 `range` の内で、今（`now`。秒）までの load の点。期間がまだ始まっていなければ無い（聞かない）。
pub fn samples(range: Range, step: i64, now: i64) -> Option<Samples> {
    let start = ceil_div(range.from, step) * step;
    let end = (range.to - 1).min(now).div_euclid(step) * step;
    (start <= end).then_some(Samples { start, end, step })
}

/// コストとトークンの束ね 1 つ（`from <= toAt < to`。初めと終わりの束ねは期間で切る）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bin {
    pub from: i64,
    pub to: i64,
    /// コスト（100 万分の 1 ドル）。
    pub cost: i64,
    /// トークンの数（入力・cache の読みと書き・出力の計）。
    pub tokens: i64,
    pub requests: i64,
    /// この束ねに行の在ったセッションと、その束ねの中のコストとトークン（同じ行から足す。コストの高い順、同じなら id の順）。
    /// 名・役割・課題は、答えの `sessions`（帯）を id で引く。
    pub sessions: Vec<BinSession>,
}

/// 束ね 1 つの中の、セッション 1 つのコストとトークン。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BinSession {
    pub id: String,
    pub cost: i64,
    pub tokens: i64,
}

/// セッションの帯 1 つ。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Band {
    pub id: String,
    /// 名（castlist が行と一緒に返さなければ無い）。
    pub name: Option<String>,
    /// 役割・課題（`/api/usage` と同じ決まり。読めなければ無い）。
    pub role: Option<String>,
    pub subject: Option<String>,
    /// 期間の内の行の、区間の初めのいちばん早い時刻（期間の初めより前なら、期間の初め）。
    pub from: i64,
    /// 期間の内の行の、区間の終わりのいちばん遅い時刻。
    pub to: i64,
    pub cost: i64,
    pub tokens: i64,
}

/// host の load（`node_load1`）の点。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Load {
    /// `[時刻, 値]`（時刻の順）。
    pub points: Vec<(i64, f64)>,
}

/// 行から作る物。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tally {
    /// プロジェクトの候補（`/api/usage` の `tally.projects` と同じ）。
    pub projects: Vec<Choice>,
    /// コストとトークンの束ね（時の順。行の無い束ねも 0 で入れる）。
    pub usage: Vec<Bin>,
    /// セッションの帯（始まりの順、同じなら名の順）。
    pub sessions: Vec<Band>,
}

/// `GET /api/observatory` の答え。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Observatory {
    pub window: Range,
    /// 期間を 3 つの名から選んだのなら、その名（`from`・`to` で直に決めたなら無い）。
    pub period: Option<Period>,
    /// 絞ったプロジェクト（無ければ、みな）。
    pub project: Option<String>,
    /// load の点の間（秒）。
    pub step: i64,
    /// コストとトークンの束ねの長さ（秒。`step` の倍数）。
    pub bin: i64,
    /// castlist が読み始めた時刻。
    pub as_of: i64,
    /// 読んだ行の数（プロジェクトで絞る前）。
    pub read: usize,
    /// 途中で止めた訳（全部を読めていれば無い）。
    pub cut: Option<Cut>,
    #[serde(flatten)]
    pub tally: Tally,
    /// host の load。Prometheus の聞く先の設定が無い・聞けなければ訳。
    pub load: Section<Load>,
}

/// 期間の内でプロジェクト `project` の行を、束ねとセッションの帯にまとめる。
/// `window` は期間（ミリ秒）、`bin` は束ねの長さ（秒）。
pub fn tally(
    window: Window,
    bin: i64,
    rows: &[Row],
    sessions: &[Session],
    project: Option<&str>,
) -> Tally {
    let range = Range::of(window);
    let of: HashMap<&str, &Session> = sessions.iter().map(|s| (s.id.as_str(), s)).collect();
    let picked = summary::pick(window, rows, sessions, project);
    Tally {
        projects: summary::projects(window, rows, &of),
        usage: bins(range, bin, &picked),
        sessions: bands(range, &picked, &of),
    }
}

/// 期間を `bin` の束ねに分け（UNIX の秒の 0 からの `bin` の倍数を境に）、行を区間の終わりの時刻の束ねに足す。束ねの中の
/// セッションごとのコストとトークンも、同じ行から足す（行の無い束ねには、そのセッションを入れない）。
fn bins(range: Range, bin: i64, rows: &[&Row]) -> Vec<Bin> {
    let bin = bin.max(1);
    let start = range.from.div_euclid(bin) * bin;
    let mut out = Vec::new();
    let mut at = start;
    while at < range.to {
        out.push(Bin {
            from: at.max(range.from),
            to: (at + bin).min(range.to),
            ..Bin::default()
        });
        at += bin;
    }
    let mut by_session: Vec<BTreeMap<&str, (i64, i64)>> = vec![BTreeMap::new(); out.len()];
    for row in rows {
        let index = (row.to_at.div_euclid(1000) - start).div_euclid(bin);
        let Some(i) = usize::try_from(index).ok().filter(|i| *i < out.len()) else {
            continue;
        };
        let slot = &mut out[i];
        let tokens = row.tokens.total();
        slot.cost = slot.cost.saturating_add(row.cost);
        slot.tokens = slot.tokens.saturating_add(tokens);
        slot.requests = slot.requests.saturating_add(row.api_request_count);
        let sum = by_session[i].entry(row.session_id.as_str()).or_default();
        *sum = (sum.0.saturating_add(row.cost), sum.1.saturating_add(tokens));
    }
    for (slot, sums) in out.iter_mut().zip(by_session) {
        slot.sessions = sums
            .into_iter()
            .map(|(id, (cost, tokens))| BinSession {
                id: id.to_owned(),
                cost,
                tokens,
            })
            .collect();
        // id の順（BTreeMap）のまま、コストの高い順に（安定な並べ替え）。
        slot.sessions
            .sort_by_key(|session| std::cmp::Reverse(session.cost));
    }
    out
}

/// セッションごとの帯。
fn bands(range: Range, rows: &[&Row], of: &HashMap<&str, &Session>) -> Vec<Band> {
    let spelled = summary::spellings(of);
    let mut sums: BTreeMap<&str, Band> = BTreeMap::new();
    for row in rows {
        let (from, to) = (row.from_at.div_euclid(1000), row.to_at.div_euclid(1000));
        let band = sums.entry(row.session_id.as_str()).or_insert_with(|| Band {
            from: i64::MAX,
            to: i64::MIN,
            ..Band::default()
        });
        band.from = band.from.min(from);
        band.to = band.to.max(to);
        band.cost = band.cost.saturating_add(row.cost);
        band.tokens = band.tokens.saturating_add(row.tokens.total());
    }
    let mut out: Vec<Band> = sums
        .into_iter()
        .map(|(id, band)| {
            let from = band.from.clamp(range.from, band.to);
            Band {
                id: id.to_owned(),
                name: of.get(id).map(|s| s.name.clone()),
                role: summary::role(of, id).map(str::to_owned),
                subject: summary::subject(of, &spelled, id).map(str::to_owned),
                from,
                ..band
            }
        })
        .collect();
    out.sort_by(|a, b| {
        (a.from, a.name.is_none(), &a.name, &a.id).cmp(&(b.from, b.name.is_none(), &b.name, &b.id))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::parse;
    use crate::period::{DAY, HOUR, Period, window};
    use crate::usage::{PROJECT, ROLE, Tokens};

    fn at(text: &str) -> i64 {
        parse(text).unwrap()
    }

    fn row(session: &str, from_at: &str, to_at: &str, cost: i64) -> Row {
        Row {
            session_id: session.to_owned(),
            from_at: at(from_at),
            to_at: at(to_at),
            model: "claude-opus-5-5".to_owned(),
            agent: None,
            effort: None,
            api_request_count: 2,
            tokens: Tokens {
                input: 10,
                cache_read: 70,
                cache_write_5m: 5,
                cache_write_1h: 15,
                output: 20,
            },
            cost,
            parts: None,
            peak_total_input_tokens: 0,
            buckets: Vec::new(),
            long: None,
            long_threshold: None,
        }
    }

    fn session(id: &str, name: &str, role: &str, project: &str) -> Session {
        Session {
            id: id.to_owned(),
            name: name.to_owned(),
            labels: [(ROLE, role), (PROJECT, project)]
                .into_iter()
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .collect(),
        }
    }

    fn range(period: Period) -> Range {
        Range::of(window(period, at("2026-12-26T10:00:00Z")))
    }

    #[test]
    fn 点の間は_点が_2000_を越えない_いちばん短い長さ() {
        let day = range(Period::Day);
        assert_eq!(day.length(), 86_400);
        assert_eq!(step(day), 60);
        assert_eq!(step(range(Period::Week)), 600);
        assert_eq!(step(range(Period::Month)), 1_800);
        // 直に決めた 31 日でも 2,000 を越えない。
        let longest = Range {
            from: 0,
            to: 31 * 86_400,
        };
        assert_eq!(step(longest), 1_800);
        for length in [
            3_600,
            86_400,
            3 * 86_400,
            7 * 86_400,
            30 * 86_400,
            31 * 86_400,
        ] {
            let range = Range {
                from: 0,
                to: length,
            };
            let step = step(range);
            assert!(length / step < MAX_POINTS, "{length}");
            // 値を取る間（15 秒）の倍数。
            assert_eq!(step % 15, 0, "{length}");
        }
    }

    #[test]
    fn 束ねは_点の間の倍数で_200_を越えない() {
        for (period, step_, bin_) in [
            (Period::Day, 60, 600),
            (Period::Week, 600, 3_600),
            (Period::Month, 1_800, 21_600),
        ] {
            let range = range(period);
            assert_eq!(step(range), step_, "{period:?}");
            assert_eq!(bin(range, step_), bin_, "{period:?}");
            assert_eq!(bin_ % step_, 0);
        }
        let three_days = Range {
            from: 0,
            to: 3 * 86_400,
        };
        assert_eq!(bin(three_days, step(three_days)), 1_800);
    }

    #[test]
    fn load_の点は_期間の内で_今まで() {
        let day = range(Period::Day);
        let now = day.to - 125;
        let asked = samples(day, 60, now).unwrap();
        assert_eq!(asked.start, day.from);
        // 今（終わりの 125 秒前）より後の点は聞かない。
        assert_eq!(asked.end, day.to - 180);
        assert_eq!(asked.step, 60);
        // 過ぎ切った期間は、終わりの前の点まで（終わりは期間の外）。
        assert_eq!(samples(day, 60, day.to + 10).unwrap().end, day.to - 60);
        // 境に無い初めは、次の点から。
        let odd = Range {
            from: 1_000_010,
            to: 1_000_200,
        };
        assert_eq!(samples(odd, 60, i64::MAX).unwrap().start, 1_000_020);
        // まだ始まっていない期間は聞かない。
        assert_eq!(samples(day, 60, day.from - 1), None);
    }

    #[test]
    fn 秒の期間は_ミリ秒の期間を含む() {
        let range = Range::of(Window {
            from: 1_500,
            to: 9_001,
        });
        assert_eq!(range, Range { from: 1, to: 10 });
        assert_eq!(
            Range::of(Window {
                from: 2_000,
                to: 9_000
            }),
            Range { from: 2, to: 9 }
        );
    }

    #[test]
    fn 行は区間の終わりの束ねに入り_束ねの境は_load_の点に重なる() {
        let window = window(Period::Day, at("2026-12-26T10:00:00Z"));
        let rows = vec![
            // 10 分の束ね（09:00〜09:10）の初めに入る。
            row("a", "2026-12-26T08:55:00Z", "2026-12-26T09:00:00Z", 100),
            row("a", "2026-12-26T09:01:00Z", "2026-12-26T09:09:59Z", 20),
            // 次の束ね。
            row("a", "2026-12-26T09:02:00Z", "2026-12-26T09:10:00Z", 3),
            // 期間の外（終わりは含まない）。
            row("a", "2026-12-26T09:59:00Z", "2026-12-26T10:00:00Z", 1_000),
        ];
        let t = tally(window, 600, &rows, &[], None);
        assert_eq!(t.usage.len(), 144);
        let range = Range::of(window);
        assert_eq!((t.usage[0].from, t.usage[143].to), (range.from, range.to));
        let nine = at("2026-12-26T09:00:00Z") / 1000;
        let i = usize::try_from((nine - range.from) / 600).unwrap();
        assert_eq!(t.usage[i].from, nine);
        assert_eq!((t.usage[i].cost, t.usage[i + 1].cost), (120, 3));
        assert_eq!(t.usage[i].requests, 4);
        assert_eq!(t.usage[i].tokens, 240);
        assert_eq!(t.usage.iter().map(|b| b.cost).sum::<i64>(), 123);
        // 束ねの境は、どれも load の点（60 秒の倍数）。
        assert!(t.usage.iter().all(|b| b.from % 60 == 0 && b.to % 60 == 0));
    }

    #[test]
    fn 束ねのセッションは_その束ねに行の在る物だけで_束ねの中のコストの順() {
        let window = window(Period::Day, at("2026-12-26T10:00:00Z"));
        let rows = vec![
            // a は 01:00 と 08:00 にだけ行が在る（帯は 01:00〜08:05 に掛かるが、04:00 の束ねには入らない）。
            row("a", "2026-12-26T00:55:00Z", "2026-12-26T01:00:00Z", 1_000),
            row("a", "2026-12-26T08:00:00Z", "2026-12-26T08:05:00Z", 5),
            // 04:00〜04:10 の束ねには b と c。b は期間の全体では a より小さいが、この束ねでは c より大きい。
            row("b", "2026-12-26T04:00:00Z", "2026-12-26T04:01:00Z", 30),
            row("b", "2026-12-26T04:02:00Z", "2026-12-26T04:09:00Z", 20),
            row("c", "2026-12-26T04:03:00Z", "2026-12-26T04:05:00Z", 40),
            // 08:00〜08:10 の束ねでは a と c が同じコスト（id の順）。
            row("c", "2026-12-26T08:01:00Z", "2026-12-26T08:02:00Z", 5),
        ];
        let t = tally(window, 600, &rows, &[], None);
        let find = |text: &str| {
            let from = at(text) / 1000;
            t.usage.iter().find(|b| b.from == from).unwrap()
        };
        let four = find("2026-12-26T04:00:00Z");
        let ids: Vec<_> = four
            .sessions
            .iter()
            .map(|s| (s.id.as_str(), s.cost, s.tokens))
            .collect();
        assert_eq!(ids, [("b", 50, 240), ("c", 40, 120)]);
        assert_eq!(four.sessions.iter().map(|s| s.cost).sum::<i64>(), four.cost);
        let eight = find("2026-12-26T08:00:00Z");
        let ids: Vec<_> = eight.sessions.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["a", "c"]);
        // 行の無い束ねには、だれも入らない（a の帯の途中の 06:00 も）。
        assert!(find("2026-12-26T06:00:00Z").sessions.is_empty());
    }

    #[test]
    fn 期間の初めが束ねの途中なら_初めの束ねを期間で切る() {
        let window = Window {
            from: at("2026-12-26T09:05:00Z"),
            to: at("2026-12-26T09:25:00Z"),
        };
        let t = tally(window, 600, &[], &[], None);
        let spans: Vec<_> = t.usage.iter().map(|b| b.to - b.from).collect();
        assert_eq!(spans, [300, 600, 300]);
    }

    #[test]
    fn セッションの帯は_初めの行の始まりから_終わりの行の終わりまで_プロジェクトで絞る() {
        let window = window(Period::Day, at("2026-12-26T10:00:00Z"));
        let sessions = vec![
            session(
                "a",
                "ai-118-swe.1",
                "software-engineer",
                "/work/projects/ai",
            ),
            session("b", "tpm.1", "tpm", "/work/projects/web"),
        ];
        let rows = vec![
            row("a", "2026-12-26T05:00:00Z", "2026-12-26T05:10:00Z", 10),
            row("a", "2026-12-26T08:00:00Z", "2026-12-26T08:30:00Z", 20),
            // 期間の初めより前から始まる区間は、期間の初めから。
            row("b", "2026-12-25T09:50:00Z", "2026-12-25T10:20:00Z", 5),
        ];
        let t = tally(window, 600, &rows, &sessions, None);
        let names: Vec<_> = t.sessions.iter().map(|b| b.name.as_deref()).collect();
        assert_eq!(names, [Some("tpm.1"), Some("ai-118-swe.1")]);
        let a = &t.sessions[1];
        assert_eq!(
            (a.from, a.to),
            (
                at("2026-12-26T05:00:00Z") / 1000,
                at("2026-12-26T08:30:00Z") / 1000
            )
        );
        assert_eq!((a.cost, a.tokens), (30, 240));
        assert_eq!(a.role.as_deref(), Some("software-engineer"));
        assert_eq!(a.subject.as_deref(), Some("ai-118")); // ラベルが無いので名から。
        assert_eq!(t.sessions[0].from, window.from / 1000);
        assert_eq!(t.sessions[0].subject, None);
        // プロジェクトで絞ると、帯も束ねも絞る。候補は絞る前から。
        let t = tally(window, 600, &rows, &sessions, Some("ai"));
        assert_eq!(t.sessions.len(), 1);
        assert_eq!(t.usage.iter().map(|b| b.cost).sum::<i64>(), 30);
        assert_eq!(t.projects.len(), 2);
        assert_eq!(DAY / HOUR, 24);
    }

    #[test]
    fn 答えの時刻は秒で_load_は時刻と値の組() {
        let answer = Observatory {
            window: Range { from: 0, to: 600 },
            period: Some(Period::Day),
            project: None,
            step: 60,
            bin: 600,
            as_of: 590,
            read: 0,
            cut: None,
            tally: Tally::default(),
            load: Section::Ready(Load {
                points: vec![(0, 1.5), (60, 2.25)],
            }),
        };
        let json = serde_json::to_value(&answer).unwrap();
        assert_eq!(json["window"], serde_json::json!({"from": 0, "to": 600}));
        assert_eq!(json["asOf"], 590);
        assert_eq!(
            json["load"],
            serde_json::json!({"state": "ready", "data": {"points": [[0, 1.5], [60, 2.25]]}})
        );
        assert!(json["usage"].is_array() && json["sessions"].is_array());
        assert!(json["projects"].is_array());
        let back: Observatory = serde_json::from_value(json).unwrap();
        assert_eq!(back, answer);
    }
}
