//! `GET /api/usage`: 使用量。集計の細かい決まりは core の試験が見る。ここは、castlist への問い（期間・前の期間・セッション）・
//! 答えの形・引数の誤り・castlist に聞けない時の答えを見る。
mod common;

use axum::Router;
use axum::extract::{Path, RawQuery};
use axum::http::StatusCode;

use axum::routing::get as route;
use common::castlist::{SE1, SE2, asked, page, refusal, row, session, sessions, split_row};
use common::{Fake, NOWHERE, app_on, get, json, problem, read, send};
use serde_json::Value;
use time::OffsetDateTime;
use token_usage_view_core::clock::{self, iso, parse};
use token_usage_view_core::period::{DAY, HOUR, Period};
use token_usage_view_core::query::{self, one};
use token_usage_view_core::section::Section;
use token_usage_view_core::text::Text;
use token_usage_view_core::usage::Usage;
use token_usage_view_core::usage::context::CompactWindow;

const PATH: &str = "/api/usage";

fn now() -> i64 {
    clock::millis(OffsetDateTime::now_utc())
}

/// 問いの窓の終わり（`to`）の 1 時間前に、行を置く答え。前の期間（終わりが 12 時間より前）の行は、コストを 1/10 にする。
/// `sessionId` が在れば、そのセッションの行だけ。
fn answer(raw: Option<String>) -> Value {
    let pairs = query::parse(&raw.unwrap_or_default());
    let to = parse(one(&pairs, "to").unwrap()).unwrap();
    let at = iso(to - HOUR);
    let times = if to < now() - 12 * HOUR { 1 } else { 10 };
    let rows = vec![
        split_row(SE1, &at, times),
        row(SE2, &at, (3, 500 * times, 10)),
    ];
    let rows = match one(&pairs, "sessionId") {
        Some(id) => rows.into_iter().filter(|r| r["sessionId"] == id).collect(),
        None => rows,
    };
    page(rows, sessions(), None)
}

fn usage_route() -> Router {
    Router::new().route(
        "/api/usage",
        route(
            |RawQuery(raw): RawQuery| async move { json(StatusCode::OK, &answer(raw).to_string()) },
        ),
    )
}

fn session_route() -> Router {
    Router::new().route(
        "/api/sessions/{id}",
        route(|Path(id): Path<String>| async move {
            if id == SE1 {
                let recent = iso(now() - 2 * HOUR);
                json(StatusCode::OK, &session(&id, &recent).to_string())
            } else {
                refusal(StatusCode::NOT_FOUND, "NotFound", "無い")
            }
        }),
    )
}

async fn live() -> Fake {
    Fake::start(usage_route().merge(session_route())).await
}

#[tokio::test]
async fn 概要は_今と前の期間を聞いて_まとめて返す() {
    let castlist = live().await;
    let answer: Usage = read(&app_on(&castlist.url()), PATH).await;
    assert_eq!(answer.period, Some(Period::Day));
    assert_eq!(answer.window.length(), DAY);
    assert_eq!(answer.window.to % HOUR, 0);
    assert_eq!(answer.step, HOUR);
    assert_eq!((answer.read, answer.cut), (2, None));
    assert_eq!(answer.as_of, parse("2026-11-22T06:00:00Z").unwrap());
    let tally = &answer.tally;
    // SE1 は内訳の在る行（コスト 10,000）、SE2 は内訳の無い行（コスト 5,000）。
    assert_eq!(
        (tally.total.cost, tally.total.sessions, tally.total.requests),
        (15_000, 2, 4)
    );
    assert_eq!(
        (tally.costs.parts.cache_write_1h, tally.costs.unsplit),
        (4_000, 5_000)
    );
    assert_eq!(tally.sessions[0].name.as_deref(), Some("se.1"));
    assert_eq!(tally.sessions[0].effort.as_deref(), Some("high"));
    assert_eq!(tally.sessions[0].subject.as_deref(), Some("AI-118"));
    let roles: Vec<_> = tally.roles.iter().map(|r| r.name.as_deref()).collect();
    assert_eq!(roles, [Some("software-engineer"), Some("tpm")]);
    let projects: Vec<_> = tally.projects.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(projects, ["ai", "web"]);
    assert_eq!(tally.projects[0].path, "/work/projects/ai");
    assert_eq!(tally.spans.len(), 24);
    let Some(Section::Ready(previous)) = &answer.previous else {
        panic!("前の期間: {:?}", answer.previous);
    };
    assert_eq!(previous.total.cost, 1_500);
    // 前の期間は、1 日前から、今の期間の過ぎた所（今）と同じだけ（まだ来ていない時間を比べない）。
    assert_eq!(previous.window.from, answer.window.from - DAY);
    let elapsed = previous.window.to + DAY;
    assert!(
        answer.window.to - HOUR <= elapsed && elapsed <= now(),
        "{previous:?}"
    );
    assert_eq!((&answer.session, &answer.context), (&None, &None));
    // 今の窓と前の窓を、1 度ずつ聞く。どれも Host は 127.0.0.1。
    let mut asked = asked(&castlist, "/api/usage");
    asked.sort();
    let windows: Vec<_> = asked
        .iter()
        .map(|q| {
            (
                parse(one(q, "from").unwrap()).unwrap(),
                parse(one(q, "to").unwrap()).unwrap(),
            )
        })
        .collect();
    assert_eq!(
        windows,
        [
            (previous.window.from, previous.window.to),
            (answer.window.from, answer.window.to)
        ]
    );
    assert!(
        asked
            .iter()
            .all(|q| one(q, "maxResults") == Some("1000") && one(q, "sessionId").is_none())
    );
    assert!(
        castlist
            .seen()
            .iter()
            .all(|s| s.header("host") == Some("127.0.0.1"))
    );
}

#[tokio::test]
async fn プロジェクトで絞っても_候補は減らず_前の期間も同じプロジェクトで絞る() {
    let castlist = live().await;
    let answer: Usage = read(&app_on(&castlist.url()), "/api/usage?period=7d&project=web").await;
    assert_eq!((answer.period, answer.step), (Some(Period::Week), DAY));
    assert_eq!(answer.project.as_deref(), Some("web"));
    assert_eq!(answer.tally.total.cost, 5_000);
    assert_eq!(answer.tally.projects.len(), 2);
    let Some(Section::Ready(previous)) = &answer.previous else {
        panic!("{:?}", answer.previous);
    };
    assert_eq!(previous.total.cost, 500);
    // プロジェクトは castlist に渡さない。
    assert!(
        asked(&castlist, "/api/usage")
            .iter()
            .all(|q| one(q, "label").is_none())
    );
}

#[tokio::test]
async fn セッションの画面は_そのセッションの行と頭を聞き_前の期間は聞かない() {
    let castlist = live().await;
    let path = format!("/api/usage?session={SE1}");
    let answer: Usage = read(&app_on(&castlist.url()), &path).await;
    // 既定の期間は 30 日。
    assert_eq!(answer.period, Some(Period::Month));
    assert_eq!(answer.window.length(), 30 * DAY);
    assert_eq!(answer.previous, None);
    assert_eq!(answer.tally.total.sessions, 1);
    let Some(Section::Ready(head)) = &answer.session else {
        panic!("{:?}", answer.session);
    };
    assert_eq!(
        (head.name.as_str(), head.cli.as_deref()),
        ("se.1", Some("claude"))
    );
    assert_eq!(
        (head.model.as_deref(), head.effort.as_deref()),
        (Some("claude-opus-5-5"), Some("high"))
    );
    // ラベルは鍵の順。
    let keys: Vec<_> = head.labels.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        keys,
        ["tpm.compact-window", "tpm.key", "tpm.project", "tpm.role"]
    );
    // プロジェクトは folder の終わりの名、課題はメンバーの Key の親。
    assert_eq!(
        (
            head.project.as_deref(),
            head.role.as_deref(),
            head.subject.as_deref()
        ),
        (Some("ai"), Some("staff-engineer"), Some("AI-118"))
    );
    // 自動の圧縮の窓はラベルから。要約は期間の内の物だけ（2026-01-01 の物は入れない）で、前と後のトークンの数を読む。
    assert_eq!(
        head.window,
        Some(CompactWindow {
            tokens: 200_000,
            set: true
        })
    );
    assert_eq!(head.compactions.len(), 1, "{:?}", head.compactions);
    assert_eq!(head.compactions[0].tokens, Some((190_000, 12_000)));
    assert!(answer.window.contains(head.compactions[0].at));
    // 文脈の伸びの図の分は、そのセッションの main の行の時ごとの最大（行は窓の終わりの 1 時間前に 1 つ）。
    let context = answer
        .context
        .as_ref()
        .expect("セッションの画面には図の分が在る");
    let peaks: Vec<_> = context.peaks.iter().map(|p| (p.at, p.tokens)).collect();
    assert_eq!(peaks, [(answer.window.to - HOUR, 50_000)]);
    assert_eq!((&context.line, context.hours.len()), (&None, 0));
    let asked = asked(&castlist, "/api/usage");
    assert_eq!(asked.len(), 1);
    assert_eq!(one(&asked[0], "sessionId"), Some(SE1));
}

#[tokio::test]
async fn 無いセッションは_頭だけを訳にして_行は返す() {
    let castlist = live().await;
    let answer: Usage = read(
        &app_on(&castlist.url()),
        "/api/usage?session=019a0000-0000-7000-8000-0000000000ff",
    )
    .await;
    assert_eq!(
        answer.session,
        Some(Section::Failed(Text::new("session-unknown")))
    );
    assert_eq!(answer.tally.total.cost, 0);
}

#[tokio::test]
async fn 直に決めた期間で聞く() {
    let castlist = live().await;
    let path = "/api/usage?from=2026-12-01T00:00:00Z&to=2026-12-08T00:00:00Z";
    let answer: Usage = read(&app_on(&castlist.url()), path).await;
    assert_eq!(answer.period, None);
    assert_eq!(answer.window.from, parse("2026-12-01T00:00:00Z").unwrap());
    assert_eq!(answer.step, DAY);
    assert_eq!(answer.tally.total.cost, 1_500);
}

#[tokio::test]
async fn まだ始まっていない期間は_前の期間を聞かない() {
    let castlist = live().await;
    let path = "/api/usage?from=2099-01-01T00:00:00Z&to=2099-01-02T00:00:00Z";
    let answer: Usage = read(&app_on(&castlist.url()), path).await;
    assert!(answer.previous.is_none(), "{:?}", answer.previous);
}

#[tokio::test]
async fn 引数の誤りは_400_で_castlist_に聞かない() {
    let app = app_on(NOWHERE);
    for (path, why) in [
        (
            "/api/usage?week=1",
            Text::new("params-unknown")
                .with("name", "week")
                .with("known", ["period", "from", "to", "project", "session"]),
        ),
        (
            "/api/usage?project=a&project=b",
            Text::new("params-once").with("name", "project"),
        ),
        (
            "/api/usage?period=1y",
            Text::new("params-period").with("known", ["24h", "7d", "30d"]),
        ),
        (
            "/api/usage?from=yesterday&to=2026-12-01T00:00:00Z",
            Text::new("params-time").with("name", "from"),
        ),
        (
            "/api/usage?from=2026-12-01T00:00:00Z",
            Text::new("params-window"),
        ),
        (
            "/api/usage?period=7d&from=2026-12-01T00:00:00Z&to=2026-12-02T00:00:00Z",
            Text::new("params-window"),
        ),
        (
            "/api/usage?from=2026-12-02T00:00:00Z&to=2026-12-01T00:00:00Z",
            Text::new("period-not-after"),
        ),
        (
            "/api/usage?from=2026-11-01T00:00:00Z&to=2026-12-03T00:00:00Z",
            Text::new("period-too-long").with("days", 31),
        ),
        // castlist のセッションの id は、小文字の UUID だけ。
        (
            "/api/usage?session=s-none",
            Text::new("params-session").with("id", "s-none"),
        ),
        (
            "/api/usage?session=019A0000-0000-7000-8000-000000000001",
            Text::new("params-session").with("id", "019A0000-0000-7000-8000-000000000001"),
        ),
    ] {
        let (status, headers, body) = send(&app, get(path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {body}");
        assert_eq!(
            problem(&headers, &body, "ValidationException").why,
            why,
            "{path}"
        );
    }
}

#[tokio::test]
async fn castlist_に聞けなければ_503_で訳を返す() {
    let (status, headers, body) = send(&app_on(NOWHERE), get(PATH)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let why = Text::new("upstream-failed")
        .with("service", "castlist")
        .with("why", Text::new("upstream-unreachable"));
    assert_eq!(problem(&headers, &body, "Unavailable").why, why);
}

#[tokio::test]
async fn 前の期間だけ聞けなければ_そこだけ訳にする() {
    let flaky = Router::new().route(
        "/api/usage",
        route(|RawQuery(raw): RawQuery| async move {
            let pairs = query::parse(raw.as_deref().unwrap_or_default());
            let to = parse(one(&pairs, "to").unwrap()).unwrap();
            if to < now() - 12 * HOUR {
                return refusal(StatusCode::SERVICE_UNAVAILABLE, "Unavailable", "混んでいる");
            }
            json(StatusCode::OK, &answer(raw).to_string())
        }),
    );
    let castlist = Fake::start(flaky).await;
    let answer: Usage = read(&app_on(&castlist.url()), PATH).await;
    assert_eq!(answer.tally.total.cost, 15_000);
    let why = Text::new("upstream-failed")
        .with("service", "castlist")
        .with("why", Text::new("upstream-returned").with("status", 503));
    assert_eq!(answer.previous, Some(Section::Failed(why)));
}

#[tokio::test]
async fn ページをたどり_セッションはページをまたいで_1_度ずつ() {
    let paged = Router::new().route(
        "/api/usage",
        route(|RawQuery(raw): RawQuery| async move {
            let pairs = query::parse(raw.as_deref().unwrap_or_default());
            let to = parse(one(&pairs, "to").unwrap()).unwrap();
            let at = iso(to - HOUR);
            let body = match one(&pairs, "nextToken") {
                None => page(vec![row(SE1, &at, (1, 100, 0))], sessions(), Some("p2")),
                Some(_) => page(vec![row(SE1, &at, (1, 200, 0))], sessions(), None),
            };
            json(StatusCode::OK, &body.to_string())
        }),
    );
    let castlist = Fake::start(paged).await;
    let answer: Usage = read(
        &app_on(&castlist.url()),
        &format!("/api/usage?session={SE1}"),
    )
    .await;
    assert_eq!((answer.read, answer.tally.total.cost), (2, 300));
    assert_eq!(answer.tally.sessions[0].name.as_deref(), Some("se.1"));
}
