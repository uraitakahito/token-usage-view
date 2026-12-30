//! 長い入力の割増: model ごとの境（total input tokens）を越えたリクエストと、そのために余分にかかったコスト。
//!
//! - 送り手が数えた欄（[`Row::long`]・[`Row::long_threshold`]）の在る行は、その数と余分を足す。
//! - 欄の無い行（前の行）は、記録の段（[`BUCKET_WIDTH`] 刻み）から、境と倍の表（[`THRESHOLDS`]）で数える。1 つの行を両方では
//!   数えない。段から数えた数は近い値（境をまたぐ段は「越えたか分からない」に数える）。
//! - 送り手が数えて境を付けなかった行は、割増の無い model の行（数えない）。表にも無く、欄も無い model は「割増が分からない」。
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::Row;

/// 段の幅（トークン）。段 n は、total input tokens が n×25,000 以上 (n+1)×25,000 未満。
pub const BUCKET_WIDTH: i64 = 25_000;

/// 境と倍の字（画面が訳す）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Terms {
    /// 100,000 tokens を越えると、どの欄も 5 倍。
    Haiku,
    /// 272,000 tokens を越えると、入力と cache が 2 倍・出力が 1.5 倍。
    Astra,
}

/// model の割増の決まり。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Threshold {
    /// model の名（日付の付いた名 `<名>-<数字>` も、同じ model と見る）。
    pub model: &'static str,
    /// 割増の境（total input tokens がこれを越えると割増）。割増の無い model は無い。
    pub tokens: Option<i64>,
    /// 越えたと数える段の始め（段 n は n × 25,000 以上）。
    pub over_from: i32,
    /// 境をまたぐ段（越えたかどうか分からない）。
    pub straddle: Option<i32>,
    /// 余分 = 越えた段のコスト × 分子 / 分母。倍が欄ごとに違って出せない model は無い。
    pub extra: Option<(i64, i64)>,
    pub terms: Option<Terms>,
}

/// 境と倍の表。
///
/// - `claude-haiku-5-5`: 入力が 100,000 tokens を越えると、どの欄も 5 倍（Anthropic の値段のページ
///   <https://platform.claude.com/docs/en/about-claude/pricing> の Long context pricing。2026-12-25 に見た）。段の端が境に
///   合うので、段 4 から上を越えたと数える。記録の段のコストは、送り手が割増の値段で数えた物なので、余分はコスト × 4/5（コスト − コスト/5）。
/// - `gpt-6.3-astra`: 入力が 272,000 tokens を越えると、入力と cache が 2 倍・出力が 1.5 倍（OpenAI の値段のページ
///   <https://developers.openai.com/api/docs/pricing>。2026-12-25 に見た）。倍が欄ごとに違い、段は欄を分けないので、余分は
///   出せない。段 10（250k〜275k）は境をまたぐ。
/// - そのほかの Claude（Opus 5.5・Opus 5.6・Sonnet 5.5・Sonnet 5.6・Fable 5.2）: 1M まで割増が無い（同じ Anthropic のページ）。
pub const THRESHOLDS: [Threshold; 7] = [
    Threshold {
        model: "claude-haiku-5-5",
        tokens: Some(100_000),
        over_from: 4,
        straddle: None,
        extra: Some((4, 5)),
        terms: Some(Terms::Haiku),
    },
    Threshold {
        model: "gpt-6.3-astra",
        tokens: Some(272_000),
        over_from: 11,
        straddle: Some(10),
        extra: None,
        terms: Some(Terms::Astra),
    },
    none("claude-opus-5-5"),
    none("claude-opus-5-6"),
    none("claude-sonnet-5-5"),
    none("claude-sonnet-5-6"),
    none("claude-fable-5-2"),
];

/// 割増の無い model の行。
const fn none(model: &'static str) -> Threshold {
    Threshold {
        model,
        tokens: None,
        over_from: i32::MAX,
        straddle: None,
        extra: None,
        terms: None,
    }
}

/// `model` の決まり。名が同じか、名のすぐ後が `-` と数字だけ（日付の付いた名）の時だけ当てる（`-mini` などの別の model には
/// 当てない）。表に無ければ無い（割増は分からない）。
pub fn threshold(model: &str) -> Option<&'static Threshold> {
    THRESHOLDS.iter().find(|threshold| {
        let rest = model.strip_prefix(threshold.model);
        rest.is_some_and(|rest| {
            rest.is_empty()
                || rest.strip_prefix('-').is_some_and(|date| {
                    !date.is_empty() && date.bytes().all(|b| b.is_ascii_digit())
                })
        })
    })
}

/// 節の全部。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Long {
    /// 境の在る model ごと（表の順。表に無い物は後ろに名の順）。
    pub models: Vec<Model>,
    /// 期間にリクエストの在った、表に無く欄も無い model（割増が分からない）。
    pub unknown: Vec<String>,
    /// 段から数えた行が在る（数が近い値）。
    pub banded: bool,
}

/// 境の在る model 1 つ。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    pub model: String,
    pub threshold: i64,
    pub terms: Option<Terms>,
    pub requests: i64,
    /// 越えた回。
    pub over: i64,
    /// 境をまたぐ段に入った回（越えたかどうか分からない）。
    pub straddle: i64,
    /// 余分（100 万分の 1 ドル）。どの行からも出せない model は無い。
    pub extra: Option<i64>,
    /// 余分を出せない行で越えた回が在る（余分は、出せた行の分だけ）。
    pub extra_partial: bool,
    /// 最大の total input tokens。
    pub peak: i64,
}

impl Model {
    /// 最大が境の手前 1 段の内なら、境までの残り（tokens）。
    pub fn near(&self) -> Option<i64> {
        let left = self.threshold - self.peak;
        (0 < left && left <= BUCKET_WIDTH).then_some(left)
    }
}

/// 行から、節を数える。
pub fn summarize(rows: &[&Row]) -> Long {
    let mut models: BTreeMap<String, Model> = BTreeMap::new();
    let mut unknown = BTreeSet::new();
    let mut banded = false;
    for row in rows {
        // 送り手が数えて、境を付けなかった行は、割増の無い model（「分からない」でもない）。
        if row.long.is_some() && row.long_threshold.is_none() {
            continue;
        }
        let rule = threshold(&row.model);
        // 境は、送り手の欄を先に使う。
        let Some(tokens) = row.long_threshold.or(rule.and_then(|rule| rule.tokens)) else {
            if rule.is_none() && row.api_request_count > 0 {
                unknown.insert(row.model.clone());
            }
            continue;
        };
        let (over, extra, straddle) = match (row.long, rule) {
            (Some(long), _) => (long.requests, Some(long.extra), 0),
            (None, Some(rule)) => {
                banded = true;
                let over_buckets = row.buckets.iter().filter(|b| b.bucket >= rule.over_from);
                let (over, cost) = over_buckets.fold((0i64, 0i64), |(n, c), b| {
                    (
                        n.saturating_add(b.api_request_count),
                        c.saturating_add(b.cost),
                    )
                });
                let straddle = row
                    .buckets
                    .iter()
                    .filter(|b| Some(b.bucket) == rule.straddle)
                    .map(|b| b.api_request_count)
                    .sum();
                let extra = rule.extra.map(|(num, den)| cost.saturating_mul(num) / den);
                (over, extra, straddle)
            }
            // 欄の境だけ在って数の無い行は、数えようがない。
            (None, None) => continue,
        };
        let name = rule.map_or(row.model.as_str(), |rule| rule.model);
        let model = models.entry(name.to_owned()).or_insert_with(|| Model {
            model: name.to_owned(),
            threshold: tokens,
            terms: rule.and_then(|rule| rule.terms),
            ..Model::default()
        });
        // 欄の境は、表の値より先（行の順に依らない）。
        if row.long_threshold.is_some() {
            model.threshold = tokens;
        }
        model.requests = model.requests.saturating_add(row.api_request_count);
        model.over = model.over.saturating_add(over);
        model.straddle = model.straddle.saturating_add(straddle);
        model.peak = model.peak.max(row.peak_total_input_tokens);
        match extra {
            Some(extra) => {
                model.extra = Some(model.extra.unwrap_or_default().saturating_add(extra))
            }
            None => model.extra_partial |= over > 0,
        }
    }
    let mut models: Vec<Model> = models.into_values().collect();
    for model in &mut models {
        // 余分を 1 つも出せなければ「出せない」で、「出せた分だけ」ではない。
        model.extra_partial &= model.extra.is_some();
    }
    let place = |m: &Model| {
        THRESHOLDS
            .iter()
            .position(|t| t.model == m.model)
            .unwrap_or(usize::MAX)
    };
    models.sort_by(|a, b| place(a).cmp(&place(b)).then_with(|| a.model.cmp(&b.model)));
    Long {
        models,
        unknown: unknown.into_iter().collect(),
        banded,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::{Bucket, LongCount, Tokens};

    fn row(model: &str, buckets: &[(i32, i64, i64)]) -> Row {
        Row {
            session_id: "s".into(),
            from_at: 0,
            to_at: 0,
            model: model.into(),
            agent: None,
            effort: None,
            api_request_count: buckets.iter().map(|b| b.1).sum(),
            tokens: Tokens::default(),
            cost: buckets.iter().map(|b| b.2).sum(),
            parts: None,
            peak_total_input_tokens: 90_000,
            buckets: buckets
                .iter()
                .map(|&(bucket, api_request_count, cost)| Bucket {
                    bucket,
                    api_request_count,
                    cost,
                })
                .collect(),
            long: None,
            long_threshold: None,
        }
    }

    #[test]
    fn 日付の付いた名は同じ_model_と見るが_別の名には当てない() {
        assert_eq!(threshold("claude-haiku-5-5").unwrap().tokens, Some(100_000));
        assert!(threshold("claude-haiku-5-5-20261201").is_some());
        assert!(threshold("claude-haiku-5-5-mini").is_none());
        assert!(threshold("claude-haiku-5-5-").is_none());
    }

    #[test]
    fn 欄の無い行は段から数え_欄の在る行は欄を使う() {
        let banded = row("claude-haiku-5-5", &[(3, 5, 100), (4, 2, 1_000)]);
        let mut counted = row("claude-haiku-5-5", &[(5, 9, 9_999)]);
        counted.long = Some(LongCount {
            requests: 3,
            extra: 500,
        });
        counted.long_threshold = Some(100_000);
        let long = summarize(&[&banded, &counted]);
        assert!(long.banded);
        let haiku = &long.models[0];
        assert_eq!(
            (haiku.requests, haiku.over, haiku.extra),
            (16, 5, Some(1_300))
        );
        assert_eq!(haiku.terms, Some(Terms::Haiku));
        assert_eq!(haiku.near(), Some(10_000));
    }

    #[test]
    fn 倍の違う_model_は余分を出せず_またぐ段は分からないに数える() {
        let astra = row("gpt-6.3-astra", &[(10, 4, 40), (11, 1, 10)]);
        let long = summarize(&[&astra]);
        let m = &long.models[0];
        assert_eq!(
            (m.over, m.straddle, m.extra, m.extra_partial),
            (1, 4, None, false)
        );
    }

    #[test]
    fn 割増の無い_model_は数えず_表に無い_model_は分からない() {
        let opus = row("claude-opus-5-5", &[(10, 1, 10)]);
        let mut sent = row("new-model", &[(1, 1, 1)]);
        sent.long = Some(LongCount::default());
        let other = row("mystery", &[(1, 1, 1)]);
        let long = summarize(&[&opus, &sent, &other]);
        assert!(long.models.is_empty());
        assert_eq!(long.unknown, ["mystery"]);
        // 表に無くても、送り手が境を付けて数えた行は数える。
        let mut bordered = row("new-model", &[(1, 1, 1)]);
        bordered.long = Some(LongCount {
            requests: 1,
            extra: 7,
        });
        bordered.long_threshold = Some(50_000);
        let long = summarize(&[&bordered]);
        assert_eq!(
            (
                long.models[0].model.as_str(),
                long.models[0].threshold,
                long.models[0].extra
            ),
            ("new-model", 50_000, Some(7))
        );
    }
}
