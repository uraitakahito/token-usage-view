//! `GET /paper`: レポート。`/api/usage` と同じ答えから描くので、数が揃うこと・同じ引数の誤り（400）・castlist に聞けない時（503）を、
//! HTML で見る。図の組み方と字の細かい決まりは、server の中の試験（`src/paper.rs`・`src/paper/`）が見る。
mod common;

use axum::Router;
use axum::body::Body;
use axum::extract::{RawQuery, Request};
use axum::http::{HeaderMap, StatusCode, header};
use axum::routing::get as route;
use common::castlist::{SE1, SE2, page, row, sessions, split_row};
use common::{Fake, NOWHERE, app_on, error_type, json, read, send};
use serde_json::Value;
use token_usage_view_core::clock::{iso, parse};
use token_usage_view_core::number::dollars;
use token_usage_view_core::period::HOUR;
use token_usage_view_core::query::{self, one};
use token_usage_view_core::usage::Usage;

/// 過ぎ切った 1 日（今の時刻に依らない）。
const WINDOW: &str = "from=2026-12-01T00:00:00Z&to=2026-12-02T00:00:00Z";

/// 問いの窓の終わりの 1 時間前に、SE1（$10.00。コストの内訳つき）と SE2（$5.00）の行を置く答え。
fn answer(raw: Option<String>) -> Value {
    let pairs = query::parse(&raw.unwrap_or_default());
    let to = parse(one(&pairs, "to").unwrap()).unwrap();
    let at = iso(to - HOUR);
    let rows = vec![
        split_row(SE1, &at, 10_000),
        row(SE2, &at, (3, 5_000_000, 10)),
    ];
    page(rows, sessions(), None)
}

async fn live() -> Fake {
    Fake::start(Router::new().route(
        "/api/usage",
        route(
            |RawQuery(raw): RawQuery| async move { json(StatusCode::OK, &answer(raw).to_string()) },
        ),
    ))
    .await
}

/// 言葉 `lang` のブラウザからの `GET`。
fn ask(path: &str, lang: &str) -> Request {
    Request::builder()
        .uri(path)
        .header(header::HOST, "127.0.0.1:8822")
        .header(header::ACCEPT_LANGUAGE, lang)
        .body(Body::empty())
        .unwrap()
}

/// HTML の答えの header（型・CSP・言葉で替わる印）。
fn html_headers(headers: &HeaderMap, body: &str) {
    let text = |name| headers.get(name).and_then(|v| v.to_str().ok());
    assert_eq!(
        text(header::CONTENT_TYPE),
        Some("text/html; charset=utf-8"),
        "{body}"
    );
    assert_eq!(
        text(header::CONTENT_SECURITY_POLICY),
        Some(token_usage_view::PAPER_CSP)
    );
    assert_eq!(text(header::VARY), Some("Accept-Language"));
    assert!(!body.contains("<script"), "script を置かない");
    assert!(
        !body.contains("style="),
        "style 属性を書かない（CSP が断る）"
    );
}

/// 大きな字のコストの `data-micro-usd`（100 万分の 1 ドル）。
fn hero(body: &str) -> i64 {
    let (_, rest) = body
        .split_once(r#"data-micro-usd=""#)
        .unwrap_or_else(|| panic!("{body}"));
    rest.split('"').next().unwrap().parse().unwrap()
}

#[tokio::test]
async fn レポートのコストは_api_usage_と同じ答えから描き_数が揃う() {
    let castlist = live().await;
    let app = app_on(&castlist.url());
    let usage: Usage = read(&app, &format!("/api/usage?{WINDOW}")).await;
    let (status, headers, body) =
        send(&app, ask(&format!("/paper?{WINDOW}"), "ja-JP,ja;q=0.9")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    html_headers(&headers, &body);
    assert!(body.starts_with(r#"<!doctype html><html lang="ja">"#));
    let total = usage.tally.total.cost;
    assert_eq!(total, 15_000_000);
    assert_eq!(hero(&body), total);
    assert!(
        body.contains(&format!(">{}</h1>", dollars(total))),
        "{body}"
    );
    // 表のコストは、答えの役割ごと・課題ごと・セッションごと・model ごとのコスト。
    let tally = &usage.tally;
    let costs = tally
        .roles
        .iter()
        .chain(&tally.subjects)
        .map(|g| g.cost)
        .chain(tally.sessions.iter().map(|l| l.costs.cost))
        .chain(tally.models.iter().map(|m| m.cost));
    for cost in costs {
        let cell = format!(r#"<td class="num">{}</td>"#, dollars(cost));
        assert!(body.contains(&cell), "{cell}");
    }
    // コストの流れの図は、役割と課題の節の名とコストを、選べる字で持つ。
    assert!(body.contains(">software-engineer $10.00</text>"), "{body}");
    assert!(body.contains(">tpm $5.00</text>"), "{body}");
    assert!(body.contains("コストの流れ: model → 役割 → 課題"));
    // 上の帯の link は、引数を引き継ぐ（「負荷との比較」も）。
    let carried = WINDOW.replace('&', "&amp;");
    assert!(
        body.contains(&format!(r#"data-view="dashboard" href="/?{carried}""#)),
        "{body}"
    );
    assert!(body.contains(&format!(
        r#"data-view="paper" aria-current="page" href="/paper?{carried}""#
    )));
    assert!(body.contains(&format!(
        r#"<a data-view="observatory" href="/observatory?{carried}">負荷との比較</a>"#
    )));
    // プロジェクトの link も、引数を引き継いでプロジェクトだけを替える。
    assert!(
        body.contains(&format!(r#"href="/paper?{carried}&amp;project=ai""#)),
        "{body}"
    );
}

#[tokio::test]
async fn 英語のブラウザには英語で返す() {
    let castlist = live().await;
    let app = app_on(&castlist.url());
    let (status, headers, body) =
        send(&app, ask(&format!("/paper?{WINDOW}"), "en-US,ja;q=0.5")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    html_headers(&headers, &body);
    assert!(body.starts_with(r#"<!doctype html><html lang="en">"#));
    assert!(body.contains("Cost flow: model → role → subject"));
    assert!(body.contains(">Load comparison</a>"));
}

#[tokio::test]
async fn 引数の誤りは_api_usage_と同じ_400_で_訳を_html_で返し_castlist_に聞かない() {
    for (path, lang, why) in [
        (
            "/paper?week=1",
            "ja",
            "知らない引数 week（受けるのは period・from・to・project・session）",
        ),
        (
            "/paper?period=1y",
            "en",
            "The argument period is one of 24h, 7d, 30d",
        ),
        (
            "/paper?session=s-none",
            "ja",
            "引数 session の s-none は、castlist のセッションの id（小文字の UUID）の形でない",
        ),
    ] {
        let (status, headers, body) = send(&app_on(NOWHERE), ask(path, lang)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {body}");
        assert_eq!(error_type(&headers), "ValidationException", "{path}");
        html_headers(&headers, &body);
        assert!(
            body.contains(&format!(r#"<p class="why">{why}</p>"#)),
            "{path}: {body}"
        );
        // 帯は出すので、「概要」へ戻れる。
        assert!(body.contains(r#"data-view="dashboard""#), "{path}");
    }
}

#[tokio::test]
async fn castlist_に聞けなければ_503_で訳を_html_で返す() {
    let (status, headers, body) = send(&app_on(NOWHERE), ask("/paper", "ja-JP")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(error_type(&headers), "Unavailable");
    html_headers(&headers, &body);
    assert!(body.contains("<h1>レポートを表示できません</h1>"), "{body}");
    assert!(
        body.contains("castlist に聞けません（つながりません）。少し待ってから読み直してください"),
        "{body}"
    );
}
