//! 使用量（トークンの数とコスト）: `GET /api/usage` の答えの型と、castlist の使用量の行をまとめる計算。
//!
//! - [`Row`]・[`Session`] は、castlist の `ListUsage` の行と、行に出てきたセッション（server が castlist の型から写す。芯は呼ぶ側の
//!   crate に依らない）。
//! - [`summary`]: 全体・model ごとのコストの移り・役割ごと・課題ごと・セッションごと。[`long`]: 長い入力の割増。
//!   [`context`]: セッションの画面の、文脈の伸びの図。[`labels`]: ラベルから役割・課題・プロジェクトを読む決まり。
//! - どれも純な計算（HTTP・時計・file に触れない。今の時刻は、呼ぶ側が渡す）。
pub mod context;
pub mod labels;
pub mod long;
pub mod summary;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::period::{Period, Window};
use crate::section::Section;

/// 画面が読む道。
pub const API: &str = "/api/usage";
/// 画面の path（「概要」も、セッションの画面も）。
pub const PATH: &str = "/";
/// レポートの path（server が HTML を返す。引数は [`API`] と同じ）。
pub const PAPER: &str = "/paper";

/// プロジェクト・役割・課題を読むラベルの鍵。
pub const PROJECT: &str = "tpm.project";
pub const ROLE: &str = "tpm.role";
pub const SUBJECT: &str = "tpm.subject";

/// castlist のセッションの id の形か（castlist の定義の `SessionId`: 小文字の 16 進の UUID。8-4-4-4-12 字）。
pub fn is_session_id(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 36
        && bytes.iter().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => *b == b'-',
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(b),
        })
}

/// 行を読むのを、途中で止めた訳。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Cut {
    /// 行が多すぎた。
    Rows,
    /// 時間内に読み切れなかった。
    Time,
}

/// トークンの数の内訳。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tokens {
    pub input: i64,
    pub cache_read: i64,
    pub cache_write_5m: i64,
    pub cache_write_1h: i64,
    pub output: i64,
}

impl Tokens {
    pub fn add(&mut self, other: Self) {
        for (sum, more) in [
            (&mut self.input, other.input),
            (&mut self.cache_read, other.cache_read),
            (&mut self.cache_write_5m, other.cache_write_5m),
            (&mut self.cache_write_1h, other.cache_write_1h),
            (&mut self.output, other.output),
        ] {
            *sum = sum.saturating_add(more);
        }
    }

    /// cache の書き（5 分と 1 時間の計）。
    pub fn cache_write(&self) -> i64 {
        self.cache_write_5m.saturating_add(self.cache_write_1h)
    }

    /// 入力の側（入力と、cache の読みと書き）の計。
    pub fn total_input(&self) -> i64 {
        self.input
            .saturating_add(self.cache_read)
            .saturating_add(self.cache_write())
    }

    /// みなの計（入力の側と出力）。
    pub fn total(&self) -> i64 {
        self.total_input().saturating_add(self.output)
    }

    /// 入力の側のうち、cache の読みの割合（0〜1）。入力の側が 0 なら無い。
    pub fn cache_read_share(&self) -> Option<f64> {
        let whole = self.total_input();
        #[allow(clippy::cast_precision_loss)]
        (whole > 0).then(|| self.cache_read as f64 / whole as f64)
    }
}

/// コストの内訳（100 万分の 1 ドル）。castlist の行の 5 つの欄（任意の欄）と同じ。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Parts {
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write_5m: i64,
    pub cache_write_1h: i64,
}

impl Parts {
    pub fn add(&mut self, other: Self) {
        for (sum, more) in [
            (&mut self.input, other.input),
            (&mut self.output, other.output),
            (&mut self.cache_read, other.cache_read),
            (&mut self.cache_write_5m, other.cache_write_5m),
            (&mut self.cache_write_1h, other.cache_write_1h),
        ] {
            *sum = sum.saturating_add(more);
        }
    }
}

/// コストと、その内訳。内訳の欄の無い行のコストは `unsplit` に入る（`parts` の和と `unsplit` を足すと `cost`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Costs {
    pub cost: i64,
    pub parts: Parts,
    pub unsplit: i64,
}

impl Costs {
    pub fn add(&mut self, row: &Row) {
        self.cost = self.cost.saturating_add(row.cost);
        match row.parts {
            Some(parts) => self.parts.add(parts),
            None => self.unsplit = self.unsplit.saturating_add(row.cost),
        }
    }
}

/// total input tokens の段 1 つの、リクエストの数とコスト（castlist の行の `buckets`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bucket {
    pub bucket: i32,
    pub api_request_count: i64,
    pub cost: i64,
}

/// 長い入力の割増の、送り手が数えた数と余分（castlist の行の `longRequestCount`・`longExtraCostMicroUsd`。2 つとも在る行だけ）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LongCount {
    /// 割増の値段で数えた API リクエストの数。
    pub requests: i64,
    /// 割増で余分にかかったコスト（100 万分の 1 ドル）。
    pub extra: i64,
}

/// castlist の使用量の行 1 つ（セッション 1 つの、同じ種類の API リクエストのまとめ）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub session_id: String,
    /// 区間の初めの時刻（castlist の `fromAt`。「負荷との比較」のセッションの帯の始まりに使う）。
    pub from_at: i64,
    /// 区間の終わりの時刻（castlist の `toAt`。期間と刻みは、この時刻で決める）。
    pub to_at: i64,
    pub model: String,
    /// subagent の agent type（main の API リクエストなら無い）。
    pub agent: Option<String>,
    /// その区間の effort（送り手が送らなかった行には無い）。
    pub effort: Option<String>,
    pub api_request_count: i64,
    pub tokens: Tokens,
    /// コスト（100 万分の 1 ドル）。
    pub cost: i64,
    /// コストの内訳（5 つとも在る行だけ。1 つでも欠ければ無い）。
    pub parts: Option<Parts>,
    /// 区間で最大の total input tokens。
    pub peak_total_input_tokens: i64,
    pub buckets: Vec<Bucket>,
    pub long: Option<LongCount>,
    /// その行の model の割増の境（境の無い model の行と、送り手が送らなかった行には無い）。
    pub long_threshold: Option<i64>,
}

/// 行に出てきたセッション（名とラベル）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Session {
    pub id: String,
    pub name: String,
    pub labels: BTreeMap<String, String>,
}

/// セッションの画面の頭（castlist の `GetSession`）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionHead {
    pub id: String,
    pub name: String,
    /// ラベル（鍵の順）。
    pub labels: Vec<(String, String)>,
    /// 最新の model と effort（castlist の `currentSettings`。無ければ無い）。
    pub model: Option<String>,
    pub effort: Option<String>,
    /// セッションを動かす CLI の名。
    pub cli: Option<String>,
    /// プロジェクトの見せる名（folder の終わりの名。[`labels::project_name`]）・役割・課題（[`labels`] の決まり）。
    pub project: Option<String>,
    pub role: Option<String>,
    pub subject: Option<String>,
    /// 自動の圧縮の窓（Claude Code のセッションだけ。[`context::compact_window`]）。
    pub window: Option<context::CompactWindow>,
    /// 期間の内の要約（圧縮）の時刻（castlist の出来事 `compacted`。時刻の順）。
    pub compactions: Vec<context::Compaction>,
}

/// 前の期間（[`crate::period::previous`]）の全体。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Previous {
    pub window: Window,
    pub total: summary::Total,
    /// 途中で止めた訳（全部を読めていれば無い。止めていれば差は小さめに出る）。
    pub cut: Option<Cut>,
}

/// `GET /api/usage` の答え。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub window: Window,
    /// 期間を 3 つの名から選んだのなら、その名（`from`・`to` で直に決めたなら無い）。
    pub period: Option<Period>,
    /// 図の刻みの長さ（ミリ秒）。
    pub step: i64,
    /// castlist が読み始めた時刻。
    pub as_of: i64,
    /// 読んだ行の数（プロジェクトで絞る前）。
    pub read: usize,
    /// 途中で止めた訳（全部を読めていれば無い）。
    pub cut: Option<Cut>,
    /// 絞ったプロジェクト（無ければ、みな）。
    pub project: Option<String>,
    /// セッションの画面なら、その頭（castlist に聞けなければ訳）。「概要」なら無い。
    pub session: Option<Section<SessionHead>>,
    /// 前の期間（セッションの画面には無い）。
    pub previous: Option<Section<Previous>>,
    pub tally: summary::Tally,
    /// 文脈の伸びの図の、行から作る分（セッションの画面だけ）。
    pub context: Option<context::Context>,
}

#[cfg(test)]
mod tests {
    use super::is_session_id;

    #[test]
    fn セッションの_id_は小文字の_uuid_だけ() {
        assert!(is_session_id("019a0000-0000-7000-8000-00000000000f"));
        for odd in [
            "019A0000-0000-7000-8000-00000000000F",
            "s-none",
            "019a0000000070008000000000000001",
            "019a0000-0000-7000-8000-00000000000",
            "019a0000-0000-7000-8000-00000000000g",
            "019a0000_0000-7000-8000-000000000001",
            "",
        ] {
            assert!(!is_session_id(odd), "{odd}");
        }
    }
}
