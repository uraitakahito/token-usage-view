//! `GET /api/observatory`: 「負荷との比較」。束ねと点の間の細かい決まりは core の試験が見る。ここは、castlist と Prometheus への問い・
//! 答えの形・Prometheus が無い／落ちた／誤りを返した時の load の節・引数の誤り・`/observatory` の画面を見る。
mod common;

use axum::Router;
use axum::extract::RawQuery;
use axum::http::{StatusCode, header};
use axum::routing::get as route;
use common::castlist::{SE1, SE2, asked, page, row, sessions};
use common::{Fake, NOWHERE, get, json, problem, read, send};
use serde_json::{Value, json};
use time::OffsetDateTime;
use token_usage_view_core::clock::{self, iso, parse};
use token_usage_view_core::observatory::Observatory;
use token_usage_view_core::period::{DAY, HOUR, Period};
use token_usage_view_core::query::{self, one};
use token_usage_view_core::section::Section;
use token_usage_view_core::text::Text;

const PATH: &str = "/api/observatory";
/// 送る問いの字（server が決めた物）。
const QUERY: &str = r#"node_load1{job="node"}"#;

fn now() -> i64 {
    clock::millis(OffsetDateTime::now_utc())
}

/// castlist の代わり: 窓の終わりの 1 時間前に、2 つのセッションの行。
async fn castlist() -> Fake {
    Fake::start(Router::new().route(
        "/api/usage",
        route(|RawQuery(raw): RawQuery| async move {
            let pairs = query::parse(&raw.unwrap_or_default());
            let to = parse(one(&pairs, "to").unwrap()).unwrap();
            let at = iso(to - HOUR);
            let rows = vec![row(SE1, &at, (1, 1_000, 0)), row(SE2, &at, (3, 500, 0))];
            json(StatusCode::OK, &page(rows, sessions(), None).to_string())
        }),
    ))
    .await
}

/// Prometheus の代わり: 問いの点ごとに、load = 1.5 + 点の番号 mod 3。決めた問いの字でなければ 400（Prometheus の誤りの形）。
async fn prometheus() -> Fake {
    Fake::start(Router::new().route(
        "/api/v1/query_range",
        route(|RawQuery(raw): RawQuery| async move {
            let pairs = query::parse(&raw.unwrap_or_default());
            let number = |name: &str| one(&pairs, name).and_then(|v| v.parse::<i64>().ok());
            let (Some(start), Some(end), Some(step)) = (number("start"), number("end"), number("step"))
            else {
                return json(StatusCode::BAD_REQUEST, &bad("bad_data").to_string());
            };
            if one(&pairs, "query") != Some(QUERY) {
                return json(StatusCode::BAD_REQUEST, &bad("bad_data").to_string());
            }
            let values: Vec<Value> = (start..=end)
                .step_by(usize::try_from(step).unwrap())
                .map(|t| json!([t, format!("{}", 1.5 + ((t / step) % 3) as f64)]))
                .collect();
            let body = json!({"status": "success", "data": {"resultType": "matrix", "result": [
                {"metric": {"__name__": "node_load1", "instance": "127.0.0.1:9100", "job": "node"}, "values": values}
            ]}});
            json(StatusCode::OK, &body.to_string())
        }),
    ))
    .await
}

fn bad(kind: &str) -> Value {
    json!({"status": "error", "errorType": kind, "error": "作り物の誤り"})
}

fn app(castlist: &str, prometheus: Option<&str>) -> Router {
    token_usage_view::app_with(token_usage_view::Config {
        castlist: castlist.to_owned(),
        prometheus: prometheus.map(str::to_owned),
        ..token_usage_view::Config::default()
    })
}

#[tokio::test]
async fn 使用量の束ねと_セッションの帯と_load_を_1_つの答えで返す() {
    let (castlist, prometheus) = (castlist().await, prometheus().await);
    let answer: Observatory = read(&app(&castlist.url(), Some(&prometheus.url())), PATH).await;
    assert_eq!(answer.period, Some(Period::Day));
    // 時刻は秒。24 時間は、load が 60 秒ごと・束ねが 10 分。
    assert_eq!(answer.window.to - answer.window.from, DAY / 1000);
    assert_eq!(answer.window.to % 3_600, 0);
    assert_eq!((answer.step, answer.bin), (60, 600));
    assert_eq!(answer.tally.usage.len(), 144);
    assert_eq!(answer.as_of, parse("2026-11-22T06:00:00Z").unwrap() / 1000);
    assert_eq!(answer.read, 2);
    assert_eq!(
        answer.tally.usage.iter().map(|b| b.cost).sum::<i64>(),
        1_500
    );
    let names: Vec<_> = answer
        .tally
        .sessions
        .iter()
        .map(|b| b.name.as_deref())
        .collect();
    assert_eq!(names, [Some("se.1"), Some("tpm.1")]);
    let projects: Vec<_> = answer
        .tally
        .projects
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    assert_eq!(projects, ["ai", "web"]);
    let Section::Ready(load) = &answer.load else {
        panic!("load: {:?}", answer.load);
    };
    // load の点は、期間の初めから今まで、60 秒ごと（束ねの境はどれも点に重なる）。
    let first = load.points.first().unwrap();
    assert_eq!(
        *first,
        (
            answer.window.from,
            1.5 + ((answer.window.from / 60) % 3) as f64
        )
    );
    assert!(load.points.windows(2).all(|w| w[1].0 - w[0].0 == 60));
    let last = load.points.last().unwrap().0;
    assert!(last <= now() / 1000 && now() / 1000 - last < 120, "{last}");
    assert!(answer.tally.usage.iter().all(|b| b.from % answer.step == 0));
    // Prometheus には 1 度、決めた字で聞く。
    let asked = asked(&prometheus, "/api/v1/query_range");
    assert_eq!(asked.len(), 1);
    assert_eq!(one(&asked[0], "query"), Some(QUERY));
    assert_eq!(one(&asked[0], "step"), Some("60"));
    assert_eq!(
        one(&asked[0], "start"),
        Some(answer.window.from.to_string().as_str())
    );
    // 答えの JSON の時刻は秒で、load は [時刻, 値] の組。
    let (status, headers, body) =
        send(&app(&castlist.url(), Some(&prometheus.url())), get(PATH)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    let raw: Value = serde_json::from_str(&body).unwrap();
    assert!(raw["load"]["data"]["points"][0].is_array(), "{body}");
    assert!(raw["window"]["from"].as_i64().unwrap() < 10_000_000_000);
}

#[tokio::test]
async fn 期間とプロジェクトは引数のまま_7_日は_10_分の点と_1_時間の束ね() {
    let (castlist, prometheus) = (castlist().await, prometheus().await);
    let path = "/api/observatory?period=7d&project=ai";
    let answer: Observatory = read(&app(&castlist.url(), Some(&prometheus.url())), path).await;
    assert_eq!(answer.period, Some(Period::Week));
    assert_eq!((answer.step, answer.bin), (600, 3_600));
    assert_eq!(answer.project.as_deref(), Some("ai"));
    // プロジェクトで絞る（SE1 だけ）。候補は絞る前から。
    assert_eq!(answer.tally.sessions.len(), 1);
    assert_eq!(
        answer.tally.usage.iter().map(|b| b.cost).sum::<i64>(),
        1_000
    );
    assert_eq!(answer.tally.projects.len(), 2);
    let asked = asked(&prometheus, "/api/v1/query_range");
    assert_eq!(one(&asked[0], "step"), Some("600"));
    // 直に決めた期間（過ぎ切った物）。
    let path = "/api/observatory?from=2026-12-01T00:00:00Z&to=2026-12-02T00:00:00Z";
    let answer: Observatory = read(&app(&castlist.url(), Some(&prometheus.url())), path).await;
    assert_eq!(answer.period, None);
    assert_eq!(
        answer.window.from,
        parse("2026-12-01T00:00:00Z").unwrap() / 1000
    );
    let Section::Ready(load) = &answer.load else {
        panic!("{:?}", answer.load);
    };
    assert_eq!(load.points.len(), 1_440);
}

#[tokio::test]
async fn prometheus_が落ちても_200_で_load_の節だけ訳() {
    let castlist = castlist().await;
    let (status, _, body) = send(&app(&castlist.url(), Some(NOWHERE)), get(PATH)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let answer: Observatory = serde_json::from_str(&body).unwrap();
    let why = Text::new("upstream-failed")
        .with("service", "prometheus")
        .with("why", Text::new("upstream-unreachable"));
    assert_eq!(answer.load, Section::Failed(why));
    assert_eq!(answer.tally.sessions.len(), 2);
    assert_eq!(
        answer.tally.usage.iter().map(|b| b.cost).sum::<i64>(),
        1_500
    );
}

#[tokio::test]
async fn prometheus_が誤りを返したら_状態の数を添えて_load_の節だけ訳() {
    let castlist = castlist().await;
    for (status, body) in [
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            bad("execution").to_string(),
        ),
        (StatusCode::SERVICE_UNAVAILABLE, "unavailable".to_owned()),
    ] {
        let failing = Fake::start(Router::new().route(
            "/api/v1/query_range",
            route(move || {
                let body = body.clone();
                async move { json(status, &body) }
            }),
        ))
        .await;
        let answer: Observatory = read(&app(&castlist.url(), Some(&failing.url())), PATH).await;
        let why = Text::new("upstream-failed")
            .with("service", "prometheus")
            .with(
                "why",
                Text::new("upstream-returned").with("status", status.as_u16()),
            );
        assert_eq!(answer.load, Section::Failed(why), "{status}");
    }
    // 200 でも、形の違う答え（status が error・matrix でない）は読めない答え。
    let odd = Fake::start(Router::new().route(
        "/api/v1/query_range",
        route(|| async { json(StatusCode::OK, &bad("x").to_string()) }),
    ))
    .await;
    let answer: Observatory = read(&app(&castlist.url(), Some(&odd.url())), PATH).await;
    let why = Text::new("upstream-failed")
        .with("service", "prometheus")
        .with("why", Text::new("upstream-unreadable"));
    assert_eq!(answer.load, Section::Failed(why));
}

#[tokio::test]
async fn prometheus_の設定が無ければ聞かずに_load_の節を訳にする() {
    let castlist = castlist().await;
    let answer: Observatory = read(&app(&castlist.url(), None), PATH).await;
    assert_eq!(answer.load, Section::Failed(Text::new("load-unset")));
    assert_eq!(answer.tally.sessions.len(), 2);
}

#[tokio::test]
async fn まだ始まっていない期間は_prometheus_に聞かない() {
    let (castlist, prometheus) = (castlist().await, prometheus().await);
    let path = "/api/observatory?from=2099-01-01T00:00:00Z&to=2099-01-02T00:00:00Z";
    let answer: Observatory = read(&app(&castlist.url(), Some(&prometheus.url())), path).await;
    assert_eq!(answer.load, Section::Ready(Default::default()));
    assert!(prometheus.seen().is_empty());
}

#[tokio::test]
async fn castlist_に聞けなければ_503_で訳を返す() {
    let prometheus = prometheus().await;
    let (status, headers, body) = send(&app(NOWHERE, Some(&prometheus.url())), get(PATH)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let why = Text::new("upstream-failed")
        .with("service", "castlist")
        .with("why", Text::new("upstream-unreachable"));
    assert_eq!(problem(&headers, &body, "Unavailable").why, why);
}

#[tokio::test]
async fn 引数の誤りは_api_usage_と同じ_400_で_どちらにも聞かない() {
    let (castlist, prometheus) = (castlist().await, prometheus().await);
    let app = app(&castlist.url(), Some(&prometheus.url()));
    for (path, why) in [
        (
            format!("/api/observatory?session={SE1}"),
            Text::new("params-unknown")
                .with("name", "session")
                .with("known", ["period", "from", "to", "project"]),
        ),
        (
            "/api/observatory?query=up".to_owned(),
            Text::new("params-unknown")
                .with("name", "query")
                .with("known", ["period", "from", "to", "project"]),
        ),
        (
            "/api/observatory?period=1y".to_owned(),
            Text::new("params-period").with("known", ["24h", "7d", "30d"]),
        ),
        (
            "/api/observatory?project=a&project=b".to_owned(),
            Text::new("params-once").with("name", "project"),
        ),
        (
            "/api/observatory?from=2026-12-01T00:00:00Z".to_owned(),
            Text::new("params-window"),
        ),
        (
            "/api/observatory?from=2026-11-01T00:00:00Z&to=2026-12-03T00:00:00Z".to_owned(),
            Text::new("period-too-long").with("days", 31),
        ),
    ] {
        let (status, headers, body) = send(&app, get(&path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {body}");
        assert_eq!(
            problem(&headers, &body, "ValidationException").why,
            why,
            "{path}"
        );
    }
    assert!(castlist.seen().is_empty());
    assert!(prometheus.seen().is_empty());
}

#[tokio::test]
async fn 負荷との比較の画面は_概要と同じ_html_を配る() {
    let app = common::app();
    let (status, headers, body) = send(&app, get("/observatory")).await;
    let (_, _, index) = send(&app, get("/")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "text/html; charset=utf-8"
    );
    assert_eq!(
        headers.get(header::CONTENT_SECURITY_POLICY).unwrap(),
        token_usage_view::CSP
    );
    assert_eq!(body, index);
}
