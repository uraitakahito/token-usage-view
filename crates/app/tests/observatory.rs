//! 負荷との比較（`/observatory`）の画面の試験と、「概要」・「レポート」との行き来。egui_kittest で部品を名で引いて見る（絵の比べはしない）。
#![cfg(not(target_arch = "wasm32"))]

mod common;

use common::{harness, opened};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use token_usage_view_app::{App, Effect, Failure, Lang, Status};
use token_usage_view_core::observatory::{Band, Bin, BinSession, Load, Observatory, Range, Tally};
use token_usage_view_core::period::Period;
use token_usage_view_core::section::Section;
use token_usage_view_core::text::Text;
use token_usage_view_core::usage::summary::Choice;

const SE1: &str = "019a0000-0000-7000-8000-000000000001";
/// 2026-12-26 10:00（UTC）の秒。
const TO: i64 = 1_798_279_200;

fn bin_session(id: &str, cost: i64) -> BinSession {
    BinSession {
        id: id.into(),
        cost,
        tokens: cost / 10,
    }
}

fn band(id: &str, name: &str, role: &str, from: i64, to: i64, cost: i64) -> Band {
    Band {
        id: id.into(),
        name: Some(name.into()),
        role: Some(role.into()),
        subject: Some("AI-118".into()),
        from,
        to,
        cost,
        tokens: cost / 10,
    }
}

/// 作り物の答え（7 日・1 時間の束ね・10 分の点）。
fn answer(load: Section<Load>) -> Observatory {
    let window = Range {
        from: TO - 7 * 86_400,
        to: TO,
    };
    let usage = (0..168)
        .map(|i| Bin {
            from: window.from + i * 3_600,
            to: window.from + (i + 1) * 3_600,
            cost: (i % 24) * 100_000,
            tokens: (i % 24) * 60_000,
            requests: i % 5,
            // 終わりの束ね（18:00〜19:00）にだけ、束ねの中のコストの高い順に audit.1・ai-118-swe.1。
            sessions: if i == 167 {
                vec![bin_session("s-3", 2_000_000), bin_session(SE1, 300_000)]
            } else {
                Vec::new()
            },
        })
        .collect();
    Observatory {
        window,
        period: Some(Period::Week),
        project: Some("ai".into()),
        step: 600,
        bin: 3_600,
        as_of: TO - 1_800,
        read: 40,
        cut: None,
        tally: Tally {
            projects: vec![Choice {
                name: "ai".into(),
                path: "/work/projects/ai".into(),
                sessions: 2,
            }],
            usage,
            sessions: vec![
                band(
                    SE1,
                    "ai-118-swe.1",
                    "software-engineer",
                    TO - 86_400,
                    TO - 600,
                    9_000_000,
                ),
                band(
                    "s-2",
                    "tpm.1",
                    "tpm",
                    TO - 5 * 86_400,
                    TO - 4 * 86_400,
                    1_000_000,
                ),
                // 指す時刻（18:30）より前に終わったが、同じ束ね（18:00〜19:00）の内に行が在る。
                band("s-3", "audit.1", "auditor", TO - 3_600, TO - 3_000, 10_000),
                // 期間の全体に掛かりコストも高いが、終わりの束ねに行が無い（右の板に出さない）。
                band(
                    "s-4",
                    "director.1",
                    "director",
                    TO - 6 * 86_400,
                    TO,
                    50_000_000,
                ),
            ],
        },
        load,
    }
}

fn ready() -> Section<Load> {
    Section::Ready(Load {
        points: (0..1_008)
            .map(|i| (TO - 7 * 86_400 + i * 600, 20.0 + (i % 30) as f64))
            .collect(),
    })
}

fn body(answer: &Observatory) -> Result<Vec<u8>, Failure> {
    Ok(serde_json::to_vec(answer).unwrap())
}

const SEARCH: &str = "/observatory?period=7d&project=ai";
const API: &str = "/api/observatory?period=7d&project=ai";

#[test]
fn 負荷との比較は_api_observatory_を読み_図と右の板を出す() {
    let harness = opened(SEARCH, API, body(&answer(ready())));
    assert_eq!(
        harness.state().status(),
        Status {
            state: "ready",
            lang: "ja",
            view: "observatory",
            usage: "ready",
            load: "ready",
        }
    );
    // 上の帯は、「負荷との比較」を選んだ形。期間とプロジェクトの札も出す。
    let chosen = |label: &str| harness.get_by_label(label).accesskit_node().toggled();
    assert_eq!(chosen("負荷との比較"), Some(egui::accesskit::Toggled::True));
    assert_eq!(chosen("概要"), Some(egui::accesskit::Toggled::False));
    assert_eq!(chosen("7 日"), Some(egui::accesskit::Toggled::True));
    assert_eq!(chosen("ai"), Some(egui::accesskit::Toggled::True));
    // 図（コスト・トークン・load・セッションの帯）と、右の板（castlist が読み始めた時刻のあたりの値と、その束ねに行の在ったセッション）。
    harness.get_by_label("負荷との比較の図（コスト・トークン・load・セッション 4 個）");
    harness.get_by_label("コストとトークンは 1 時間ごと・load は 10 分ごと（UTC の境で揃える）");
    harness.get_by_label("12-26 18:30 のあたり");
    harness.get_by_label("コスト（1 時間あたり）");
    harness.get_by_label("トークン（1 分あたり）");
    harness.get_by_label("load（1 分）");
    harness.get_by_label("$2.30/時");
    harness.get_by_label("23.0 K/分");
    harness.get_by_label("この束ねに行の在ったセッション");
    // 右の板のセッションは、その束ねに行の在った物だけを、束ねの中のコストの高い順に、そのコストと。
    let audit = harness.get_by_label("audit.1").rect();
    let swe = harness.get_by_label("ai-118-swe.1").rect();
    assert!(audit.top() < swe.top(), "束ねの中のコストの順");
    harness.get_by_label("$2.00");
    harness.get_by_label("$0.30");
    assert!(harness.query_by_label("tpm.1").is_none(), "束ねに行が無い");
    assert!(
        harness.query_by_label("director.1").is_none(),
        "帯は掛かるが束ねに行が無い"
    );
}

#[test]
fn load_を読めなくても_ほかの節は出す() {
    let why = Text::new("load-unset");
    let harness = opened(SEARCH, API, body(&answer(Section::Failed(why))));
    let status = harness.state().status();
    assert_eq!((status.usage, status.load), ("ready", "failed"));
    harness.get_by_label("負荷との比較の図（コスト・トークン・load・セッション 4 個）");
    harness.get_by_label("$2.30/時");
    // load の値は出せない。
    harness.get_by_label("—");
}

#[test]
fn 負荷との比較の読みが断られたら_訳と読み直すを出す() {
    let mut harness = opened(SEARCH, API, Err(Failure::Unreachable));
    assert_eq!(harness.state().status().usage, "failed");
    harness.get_by_label("server に届きません");
    harness.get_by_label("読み直す").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert!(matches!(effects.as_slice(), [Effect::Fetch(f)] if f.url == API));
}

#[test]
fn 概要から負荷との比較へ_引数のまま移り_レポートと概要へ戻れる() {
    let mut app = App::new(Lang::Ja, "?period=7d&project=ai");
    common::answer_fetch(
        &mut app,
        "/api/usage?period=7d&project=ai",
        Err(Failure::Unreachable),
    );
    let mut harness = harness(app);
    harness.get_by_label("負荷との比較").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert_eq!(effects[0], Effect::Push(SEARCH.into()));
    assert!(
        matches!(&effects[1], Effect::Fetch(f) if f.url == API),
        "{effects:?}"
    );
    assert_eq!(harness.state().status().view, "observatory");

    // 「負荷との比較」の札（期間）を押すと、「負荷との比較」の URL のまま替える。
    harness.get_by_label("24 時間").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert_eq!(
        effects[0],
        Effect::Push("/observatory?period=24h&project=ai".into())
    );

    harness.get_by_label("レポート").click();
    harness.run();
    assert_eq!(
        harness.state_mut().take_effects(),
        [Effect::Open("/paper?period=24h&project=ai".into())]
    );

    harness.get_by_label("概要").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert_eq!(effects[0], Effect::Push("/?period=24h&project=ai".into()));
    assert!(matches!(&effects[1], Effect::Fetch(f) if f.url == "/api/usage?period=24h&project=ai"));
    assert_eq!(harness.state().status().view, "dashboard");
}

#[test]
fn セッションの画面から負荷との比較へは_session_を外す() {
    let search = format!("?session={SE1}&period=7d");
    let mut app = App::new(Lang::Ja, &search);
    common::answer_fetch(
        &mut app,
        &format!("/api/usage?session={SE1}&period=7d"),
        Err(Failure::Unreachable),
    );
    let mut harness = harness(app);
    harness.get_by_label("負荷との比較").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert_eq!(effects[0], Effect::Push("/observatory?period=7d".into()));
}

#[test]
fn 戻る_進むで_path_が替われば見方も替わる() {
    let mut app = App::new(Lang::Ja, SEARCH);
    app.take_effects();
    app.moved("/?period=7d");
    assert_eq!(app.status().view, "dashboard");
    assert!(
        matches!(app.take_effects().as_slice(), [Effect::Fetch(f)] if f.url == "/api/usage?period=7d")
    );
    app.moved("/observatory");
    assert_eq!(app.status().view, "observatory");
    assert!(
        matches!(app.take_effects().as_slice(), [Effect::Fetch(f)] if f.url == "/api/observatory")
    );
}
