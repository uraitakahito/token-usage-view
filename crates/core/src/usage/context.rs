//! 文脈の伸び（セッションの画面の図）: 時ごとの、main の API リクエストの最大の total input tokens と、長い入力の割増の境・
//! 割増のリクエストの在った時、自動の圧縮の窓、要約（圧縮）の時刻。
//!
//! 行から作る分（[`context`]）と、castlist の `GetSession` から作る分（[`compact_window`]・[`Compaction`]）に分ける。subagent の
//! 行は数えない（main の会話の文脈だけを見る）。
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::Row;
use super::long::{THRESHOLDS, Terms, threshold};
use crate::period::HOUR;

/// castlist のラベル: セッションを起こす側が渡した、Claude Code の自動の圧縮の窓（`CLAUDE_CODE_AUTO_COMPACT_WINDOW`。
/// トークンの数）。
pub const COMPACT_WINDOW_LABEL: &str = "tpm.compact-window";

/// 窓を渡していない Claude Code のセッションの窓（トークンの数）。Claude Code の公式の文書
/// （<https://code.claude.com/docs/en/model-config>）の値で、"On current models with a native 1M context window, `auto` is 400K"
/// （"compaction runs at about 367K tokens"）。Claude Code のバージョンで替わりうる（2.1.334 より前は 1M）ので、替わったらここを直す。
pub const DEFAULT_COMPACT_WINDOW: i64 = 400_000;

/// 出来事の種類: 要約（圧縮）。
pub const COMPACTED: &str = "compacted";

/// 自動の圧縮の窓。会話は、この少し手前で自動で要約される。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactWindow {
    pub tokens: i64,
    /// ラベルに在った値か（無ければ、[`DEFAULT_COMPACT_WINDOW`] の推し）。
    pub set: bool,
}

/// セッションを動かす CLI の名と、ラベルから、自動の圧縮の窓。Claude Code のセッションだけに在る（Codex と、CLI の分からない
/// セッションには無い）。ラベルの値が数として読めない・0 以下の時は、渡していないのと同じ（既定）。
pub fn compact_window(cli: Option<&str>, labels: &[(String, String)]) -> Option<CompactWindow> {
    if cli != Some("claude") {
        return None;
    }
    let set = labels.iter().find(|(key, _)| key == COMPACT_WINDOW_LABEL);
    let set = set.and_then(|(_, value)| value.trim().parse::<i64>().ok());
    Some(match set.filter(|tokens| *tokens > 0) {
        Some(tokens) => CompactWindow { tokens, set: true },
        None => CompactWindow {
            tokens: DEFAULT_COMPACT_WINDOW,
            set: false,
        },
    })
}

/// 要約（圧縮）1 つ。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Compaction {
    /// castlist が受けた時刻。
    pub at: i64,
    /// 要約の前と後のトークンの数（送り手が送った時だけ）。
    pub tokens: Option<(i64, i64)>,
}

/// 時 1 つの、最大の total input tokens。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Peak {
    /// 時の初め。
    pub at: i64,
    pub tokens: i64,
}

/// 長い入力の割増の境の線。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub model: String,
    pub tokens: i64,
    /// 境と倍（表に無い model は無い）。
    pub terms: Option<Terms>,
}

/// 行から作る、文脈の伸びの図の分。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Context {
    /// 時ごとの最大（時の順）。main の API リクエストの無い時は入れない。
    pub peaks: Vec<Peak>,
    /// 割増の境（境の在る model の行が在る時。いくつも在れば表の順の初め）。
    pub line: Option<Line>,
    /// 割増のリクエストの在った時（時の初め）。
    pub hours: Vec<i64>,
}

/// 行の時（`to_at` を時の初めに切り下げた時刻）。
fn hour(row: &Row) -> i64 {
    row.to_at - row.to_at.rem_euclid(HOUR)
}

/// 行が割増のリクエストを持つか。欄の在る行は欄で、無い行は表の越えたと数える段にリクエストが在るかで決める（またぐ段は
/// 数えない）。
fn has_long(row: &Row) -> bool {
    match (row.long, threshold(&row.model)) {
        (Some(long), _) => long.requests > 0,
        (None, Some(rule)) => {
            let over = row.buckets.iter().filter(|b| b.bucket >= rule.over_from);
            over.map(|b| b.api_request_count).sum::<i64>() > 0
        }
        (None, None) => false,
    }
}

/// 行の境の線と、表の順（欄の境を先に、無ければ表。割増の無い model と、分からない model には無い）。
fn line_of(row: &Row) -> Option<(usize, Line)> {
    if row.long.is_some() && row.long_threshold.is_none() {
        return None;
    }
    let rule = threshold(&row.model);
    let tokens = row.long_threshold.or(rule.and_then(|rule| rule.tokens))?;
    let place = rule
        .and_then(|rule| THRESHOLDS.iter().position(|t| t.model == rule.model))
        .unwrap_or(usize::MAX);
    let line = Line {
        model: rule.map_or_else(|| row.model.clone(), |rule| rule.model.to_owned()),
        tokens,
        terms: rule.and_then(|rule| rule.terms),
    };
    Some((place, line))
}

/// セッション 1 つの行から、文脈の伸びの図の分を作る（subagent の行は数えない）。
pub fn context(rows: &[&Row]) -> Context {
    let mut peaks: BTreeMap<i64, i64> = BTreeMap::new();
    let mut hours: BTreeSet<i64> = BTreeSet::new();
    let mut line: Option<(usize, Line)> = None;
    for row in rows.iter().filter(|row| row.agent.is_none()) {
        let peak = peaks.entry(hour(row)).or_default();
        *peak = row.peak_total_input_tokens.max(*peak);
        if has_long(row) {
            hours.insert(hour(row));
        }
        if let Some((place, found)) = line_of(row) {
            // 表の順の初めの model。同じ model なら、欄の境を表の値より先にする（行の順に依らない）。
            let better = |(p, _): &(usize, Line)| {
                place < *p || (place == *p && row.long_threshold.is_some())
            };
            if line.as_ref().is_none_or(better) {
                line = Some((place, found));
            }
        }
    }
    Context {
        peaks: peaks
            .into_iter()
            .map(|(at, tokens)| Peak { at, tokens })
            .collect(),
        line: line.map(|(_, line)| line),
        hours: hours.into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::parse;
    use crate::usage::{Bucket, LongCount, Tokens};

    fn at(text: &str) -> i64 {
        parse(text).unwrap()
    }

    fn row(model: &str, to_at: &str, peak: i64) -> Row {
        Row {
            session_id: "s".into(),
            from_at: at(to_at),
            to_at: at(to_at),
            model: model.into(),
            agent: None,
            effort: None,
            api_request_count: 1,
            tokens: Tokens::default(),
            cost: 10,
            parts: None,
            peak_total_input_tokens: peak,
            buckets: Vec::new(),
            long: None,
            long_threshold: None,
        }
    }

    #[test]
    fn 時ごとの最大は_main_の行だけで_時の順() {
        let mut helper = row("claude-opus-5-5", "2026-12-26T10:40:00Z", 900_000);
        helper.agent = Some("Explore".into());
        let rows = [
            row("claude-opus-5-5", "2026-12-26T10:50:00Z", 120_000),
            row("claude-opus-5-5", "2026-12-26T10:10:00Z", 150_000),
            helper,
            row("claude-opus-5-5", "2026-12-26T08:30:00Z", 30_000),
        ];
        let rows: Vec<&Row> = rows.iter().collect();
        let got = context(&rows);
        assert_eq!(
            got.peaks,
            [
                Peak {
                    at: at("2026-12-26T08:00:00Z"),
                    tokens: 30_000
                },
                Peak {
                    at: at("2026-12-26T10:00:00Z"),
                    tokens: 150_000
                },
            ]
        );
        // 割増の無い model だけなら、境も割増の時も無い。
        assert_eq!((got.line, got.hours.len()), (None, 0));
    }

    #[test]
    fn 割増の境は_欄を表より先にし_割増の時は欄か越えた段で決める() {
        let mut banded = row("claude-haiku-5-5", "2026-12-26T09:20:00Z", 110_000);
        banded.buckets = vec![Bucket {
            bucket: 4,
            api_request_count: 1,
            cost: 5,
        }];
        let mut counted = row("claude-haiku-5-5", "2026-12-26T11:20:00Z", 80_000);
        counted.long = Some(LongCount {
            requests: 0,
            extra: 0,
        });
        counted.long_threshold = Some(120_000);
        let rows = [banded, counted];
        let rows: Vec<&Row> = rows.iter().collect();
        let got = context(&rows);
        assert_eq!(
            got.line,
            Some(Line {
                model: "claude-haiku-5-5".into(),
                tokens: 120_000,
                terms: Some(Terms::Haiku),
            })
        );
        // 欄の在る行は、欄の数（0）で決める。
        assert_eq!(got.hours, [at("2026-12-26T09:00:00Z")]);
    }

    #[test]
    fn 圧縮の窓は_claude_のセッションだけで_ラベルが無ければ既定() {
        let labels = |value: &str| vec![(COMPACT_WINDOW_LABEL.to_owned(), value.to_owned())];
        assert_eq!(compact_window(Some("codex"), &labels("200000")), None);
        assert_eq!(compact_window(None, &[]), None);
        assert_eq!(
            compact_window(Some("claude"), &labels(" 200000 ")),
            Some(CompactWindow {
                tokens: 200_000,
                set: true
            })
        );
        for odd in ["0", "-1", "many"] {
            assert_eq!(
                compact_window(Some("claude"), &labels(odd)),
                Some(CompactWindow {
                    tokens: DEFAULT_COMPACT_WINDOW,
                    set: false
                })
            );
        }
    }
}
