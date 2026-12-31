//! 偽の castlist の、使用量の行（ListUsage）とセッション（GetSession）。作り物の data。
use axum::http::{HeaderName, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use token_usage_view_core::query::parse;

use super::Fake;

pub const SE1: &str = "019a0000-0000-7000-8000-000000000003";
pub const SE2: &str = "019a0000-0000-7000-8000-000000000004";

/// 使用量の行。`counts` は、リクエストの数・コスト・最大の total input tokens。コストの内訳の欄は無い。
pub fn row(session: &str, at: &str, (requests, cost, peak): (i64, i64, i64)) -> Value {
    json!({
        "id": "u-1", "sessionId": session, "model": "claude-opus-5-5", "speed": "standard", "serviceTier": "standard",
        "fromAt": at, "toAt": at, "apiRequestCount": requests,
        "inputTokens": 10, "outputTokens": 20, "cacheReadTokens": 30, "cacheWrite5mTokens": 0, "cacheWrite1hTokens": 40,
        "webSearchRequests": 0, "webFetchRequests": 0, "costMicroUsd": cost, "peakTotalInputTokens": peak,
        "buckets": [], "sentAt": at, "receivedAt": at, "clockSkew": false,
    })
}

/// コストの内訳の欄（5 つ）と effort の付いた行。コストは内訳の和（100 + 200 + 300 + 0 + 400 の `times` 倍）。
pub fn split_row(session: &str, at: &str, times: i64) -> Value {
    let mut row = row(session, at, (1, 1_000 * times, 50_000));
    for (name, cost) in [
        ("inputCostMicroUsd", 100),
        ("outputCostMicroUsd", 200),
        ("cacheReadCostMicroUsd", 300),
        ("cacheWrite5mCostMicroUsd", 0),
        ("cacheWrite1hCostMicroUsd", 400),
    ] {
        row[name] = json!(cost * times);
    }
    row["effort"] = json!("high");
    row
}

/// 行に出てきたセッション（本物の形のラベル。プロジェクトは folder の path、課題は tpm.key。
/// SE1 はプロジェクト ai の software-engineer、SE2 はプロジェクト web の tpm）。
pub fn sessions() -> Vec<Value> {
    vec![
        json!({"id": SE1, "name": "se.1", "labels": {"tpm.role": "software-engineer", "tpm.project": "/work/projects/ai", "tpm.key": "AI-118"}}),
        json!({"id": SE2, "name": "tpm.1", "labels": {"tpm.role": "tpm", "tpm.project": "/work/projects/web", "tpm.key": "tpm/web"}}),
    ]
}

/// ListUsage の答えの 1 ページ。`next` が在れば、次のページの印を付ける。
pub fn page(rows: Vec<Value>, sessions: Vec<Value>, next: Option<&str>) -> Value {
    let mut page = json!({"asOf": "2026-11-22T06:00:00Z", "usage": rows, "sessions": sessions});
    if let Some(next) = next {
        page["nextToken"] = json!(next);
    }
    page
}

/// 出来事 1 つ。
fn event(id: &str, kind: &str, at: &str, detail: Value) -> Value {
    json!({"id": id, "type": kind, "detail": detail, "sentAt": at, "receivedAt": at, "clockSkew": false})
}

/// GetSession の答え（要る欄だけ）。自動の圧縮の窓のラベルは 200,000。出来事は、要約（`compacted`）が 2 つ（`recent` の時刻と、
/// 期間より前の 2026-01-01）と、入った（`entered`）が 1 つ。
pub fn session(id: &str, recent: &str) -> Value {
    let at = "2026-11-24T00:00:00Z";
    let events = [
        event("e-1", "entered", at, json!({})),
        event(
            "e-2",
            "compacted",
            recent,
            json!({"preTokens": 190_000, "postTokens": 12_000, "trigger": "auto"}),
        ),
        event("e-3", "compacted", "2026-01-01T00:00:00Z", json!({})),
    ];
    json!({
        "id": id, "name": "se.1", "kind": "ai", "issuer": "tpm", "sentAt": at, "receivedAt": at, "clockSkew": false,
        "labels": {"tpm.key": "AI-118.staff", "tpm.role": "staff-engineer", "tpm.project": "/work/projects/ai", "tpm.compact-window": "200000"},
        "bindings": [], "currentBindings": [], "events": events, "settings": [],
        "currentSettings": {"sessionId": id, "model": "claude-opus-5-5", "effort": "high", "source": "requested",
            "sentAt": at, "receivedAt": at, "clockSkew": false},
        "linksIn": [], "linksOut": [],
        "state": {"presence": "open", "present": true, "inferred": false},
        "asOf": at, "cli": "claude",
    })
}

/// 呼ぶ先の誤りの答え。
pub fn refusal(status: StatusCode, kind: &'static str, message: &str) -> Response {
    let body = json!({"message": message}).to_string();
    (
        status,
        [
            (header::CONTENT_TYPE, "application/json"),
            (HeaderName::from_static("x-amzn-errortype"), kind),
        ],
        body,
    )
        .into_response()
}

/// `path` が受けた問いの引数を、問いごとに。
pub fn asked(fake: &Fake, path: &str) -> Vec<Vec<(String, String)>> {
    fake.seen()
        .iter()
        .filter_map(|seen| {
            let (at, query) = seen.uri.split_once('?').unwrap_or((&seen.uri, ""));
            (at == path).then(|| parse(query))
        })
        .collect()
}
