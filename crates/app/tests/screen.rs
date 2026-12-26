//! 画面（[`App`]）の試験。egui_kittest で部品を名で引いて見る（絵の比べはしない）。
//!
//! 日本語の字は、試験の font に無いので、描けない字を許す（部品は名で引くので、字が描けなくても見られる）。
#![cfg(not(target_arch = "wasm32"))]

mod common;

use common::{harness, opened};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use token_usage_view_app::{App, Effect, Failure, Lang, Status};
use token_usage_view_core::VERSION;
use token_usage_view_core::period::{HOUR, Period, Window};
use token_usage_view_core::problem::Problem;
use token_usage_view_core::section::Section;
use token_usage_view_core::text::Text;
use token_usage_view_core::usage::context::{
    CompactWindow, Compaction, Context, Line as ContextLine, Peak,
};
use token_usage_view_core::usage::long::{Long, Model, Terms};
use token_usage_view_core::usage::summary::{Choice, Group, Line, ModelCost, Span, Tally, Total};
use token_usage_view_core::usage::{Costs, Parts, Previous, SessionHead, Tokens, Usage};

const SE1: &str = "019a0000-0000-7000-8000-000000000001";
/// 2026-12-26 10:00（UTC）。
const TO: i64 = 1_798_279_200_000;

fn tokens(n: i64) -> Tokens {
    Tokens {
        input: n,
        cache_read: 8 * n,
        cache_write_5m: n / 2,
        cache_write_1h: n / 2,
        output: n,
    }
}

fn group(name: Option<&str>, cost: i64) -> Group {
    Group {
        name: name.map(str::to_owned),
        sessions: 1,
        requests: 10,
        cost,
        tokens: tokens(1_000),
    }
}

/// 作り物の答え（`session` が在れば、セッションの画面の答え）。
fn usage(session: Option<Section<SessionHead>>) -> Usage {
    let window = Window {
        from: TO - 24 * HOUR,
        to: TO,
    };
    let total = Total {
        sessions: 2,
        requests: 420,
        cost: 27_190_000,
        tokens: tokens(4_000_000),
    };
    let spans = (0..24)
        .map(|i| Span {
            from: window.from + i * HOUR,
            to: window.from + (i + 1) * HOUR,
            costs: vec![i * 100_000, i * 50_000],
        })
        .collect();
    let line = |id: &str, name: &str, cost: i64| Line {
        id: id.to_owned(),
        name: Some(name.to_owned()),
        role: Some("software-engineer".to_owned()),
        subject: Some("AI-118".to_owned()),
        model: Some("claude-opus-5-5".to_owned()),
        effort: Some("high".to_owned()),
        requests: 200,
        tokens: tokens(cost / 10),
        costs: Costs {
            cost,
            parts: Parts {
                input: 1_000_000,
                output: 2_000_000,
                cache_read: 3_000_000,
                cache_write_5m: 0,
                cache_write_1h: 400_000,
            },
            unsplit: cost - 6_400_000,
        },
    };
    let previous = session.is_none().then(|| {
        Section::Ready(Previous {
            window: Window {
                from: window.from - 24 * HOUR,
                to: window.from,
            },
            total: Total {
                cost: 24_277_000,
                ..total
            },
            cut: None,
        })
    });
    Usage {
        window,
        period: Some(if session.is_some() {
            Period::Month
        } else {
            Period::Day
        }),
        step: HOUR,
        as_of: TO,
        read: 12,
        cut: None,
        project: None,
        context: session.is_some().then(|| Context {
            peaks: vec![
                Peak {
                    at: TO - 3 * HOUR,
                    tokens: 90_000,
                },
                Peak {
                    at: TO - 2 * HOUR,
                    tokens: 150_000,
                },
            ],
            line: Some(ContextLine {
                model: "claude-haiku-5-5".into(),
                tokens: 100_000,
                terms: Some(Terms::Haiku),
            }),
            hours: vec![TO - 2 * HOUR],
        }),
        session,
        previous,
        tally: Tally {
            projects: vec![
                Choice {
                    name: "ai".into(),
                    path: "/work/projects/ai".into(),
                    sessions: 2,
                },
                Choice {
                    name: "web-capture".into(),
                    path: "/work/projects/web-capture".into(),
                    sessions: 1,
                },
            ],
            total,
            costs: Costs::default(),
            models: vec![
                ModelCost {
                    name: Some("claude-opus-5-5".into()),
                    cost: 20_000_000,
                },
                ModelCost {
                    name: Some("claude-sonnet-5-6".into()),
                    cost: 7_190_000,
                },
            ],
            spans,
            roles: vec![
                group(Some("software-engineer"), 15_120_000),
                group(Some("director"), 3_120_000),
                group(None, 1),
            ],
            subjects: vec![group(Some("AI-118"), 20_000_000)],
            sessions: vec![
                line(SE1, "ai-118-swe.1", 6_400_000 + 10_000),
                line("s-2", "tpm/ai", 3_490_000 + 6_400_000),
            ],
            // 額の流れは紙面だけが描く（計器盤は使わない）。
            flows: Vec::new(),
            long: Long {
                models: vec![Model {
                    model: "claude-haiku-5-5".into(),
                    threshold: 100_000,
                    terms: Some(Terms::Haiku),
                    requests: 30,
                    over: 4,
                    straddle: 0,
                    extra: Some(800_000),
                    extra_partial: false,
                    peak: 140_000,
                }],
                unknown: vec!["mystery".into()],
                banded: true,
            },
        },
    }
}

fn body(usage: &Usage) -> Result<Vec<u8>, Failure> {
    Ok(serde_json::to_vec(usage).unwrap())
}

#[test]
fn 上の帯に題と版と_3_つの見方を出し_観測台だけが準備中() {
    for (lang, version, views, soon) in [
        (
            Lang::Ja,
            format!("版 {VERSION}"),
            ["夜の計器盤", "紙面"],
            "観測台（準備中）",
        ),
        (
            Lang::En,
            format!("Version {VERSION}"),
            ["Night dashboard", "Paper"],
            "Observatory (coming soon)",
        ),
    ] {
        let mut app = App::new(lang, "");
        let effects = app.take_effects();
        assert!(
            matches!(effects.as_slice(), [Effect::Fetch(f)] if f.url == "/api/usage"),
            "{effects:?}"
        );
        let harness = harness(app);
        harness.get_by_label("token-usage-view");
        harness.get_by_label(&version);
        for view in views {
            assert!(
                !harness.get_by_label(view).accesskit_node().is_disabled(),
                "{view} は押せる"
            );
        }
        assert!(
            harness.get_by_label(soon).accesskit_node().is_disabled(),
            "{soon} は押せない"
        );
        assert_eq!(harness.state().lang(), lang);
        assert_eq!(
            harness.state().status(),
            Status {
                state: "ready",
                lang: lang.id(),
                view: "dashboard",
                usage: "loading",
            }
        );
    }
}

#[test]
fn 計器盤は札と図と役割と表と割増を出す() {
    let harness = opened("", "/api/usage", body(&usage(None)));
    assert_eq!(harness.state().status().usage, "ready");
    // 文脈の伸びの図は、セッションの画面だけ。
    assert!(harness.query_by_label_contains("文脈の伸び").is_none());
    for label in [
        "額（24 時間）",
        "$27.19",
        "前の期間より +12 %",
        "トークン",
        "44.0 M",
        "cache 読みの割合",
        "80.0 %",
        "2 · 420",
        "1 リクエスト $0.065",
        "額の移り（model は明暗と斜線で分ける・1 時間）",
        "claude-sonnet-5-6",
        "役割ごと",
        "software-engineer",
        "director",
        "（無し）",
        "$15.12",
        "ai-118-swe.1",
        "tpm/ai",
        "課題ごと",
        "長い入力の割増",
        "claude-haiku-5-5",
        "余分 $0.80",
        "100,000 tokens を越えると、どの欄も 5 倍",
        "割増の分からない model: mystery",
    ] {
        assert!(harness.query_by_label(label).is_some(), "{label} が無い");
    }
    // 班の札。
    harness.get_by_label("みな");
    harness.get_by_label("web-capture");
}

#[test]
fn セッションを押すと額の内訳を開き_そのセッションの画面へ移れる() {
    let mut harness = opened("", "/api/usage", body(&usage(None)));
    assert!(harness.query_by_label("このセッションだけを見る").is_none());
    harness.get_by_label("ai-118-swe.1").click();
    harness.run();
    harness.get_by_label("出力 $2.00");
    harness.get_by_label("内訳の無い行 $0.01");
    harness.get_by_label("このセッションだけを見る").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert_eq!(effects[0], Effect::Push(format!("/?session={SE1}")));
    assert!(
        matches!(&effects[1], Effect::Fetch(f) if f.url == format!("/api/usage?session={SE1}"))
    );
}

#[test]
fn 期間と班の札を押すと_url_を替えて読み直す() {
    let mut harness = opened("", "/api/usage", body(&usage(None)));
    harness.get_by_label("7 日").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert_eq!(effects[0], Effect::Push("/?period=7d".into()));
    assert!(matches!(&effects[1], Effect::Fetch(f) if f.url == "/api/usage?period=7d"));
    harness.get_by_label("ai").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert_eq!(effects[0], Effect::Push("/?period=7d&project=ai".into()));
}

#[test]
fn 紙面を押すと_今の引数のまま紙面の頁を開く() {
    let search = "?period=7d&project=ai";
    let mut harness = opened(
        search,
        "/api/usage?period=7d&project=ai",
        body(&usage(None)),
    );
    harness.get_by_label("紙面").click();
    harness.run();
    assert_eq!(
        harness.state_mut().take_effects(),
        [Effect::Open("/paper?period=7d&project=ai".into())]
    );
}

#[test]
fn 読めなければ訳と読み直すを出す() {
    let why = Text::new("upstream-failed")
        .with("service", "castlist")
        .with("why", Text::new("upstream-slow"));
    let refusal = Failure::Answered {
        status: 503,
        body: serde_json::to_vec(&Problem::new(why)).unwrap(),
    };
    let mut harness = opened("?period=7d", "/api/usage?period=7d", Err(refusal));
    assert_eq!(harness.state().status().usage, "failed");
    harness.get_by_label(
        "castlist に聞けません（時間内に答えがありません）。少し待ってから読み直してください",
    );
    harness.get_by_label("読み直す").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert!(matches!(effects.as_slice(), [Effect::Fetch(f)] if f.url == "/api/usage?period=7d"));
}

#[test]
fn セッションの画面は頭に名とラベルを出し_戻る札で計器盤へ() {
    let head = SessionHead {
        id: SE1.into(),
        name: "ai-118-swe.1".into(),
        labels: vec![
            ("tpm.key".into(), "AI-118".into()),
            ("tpm.project".into(), "/work/projects/ai".into()),
            ("tpm.role".into(), "software-engineer".into()),
        ],
        model: Some("claude-opus-5-5".into()),
        effort: Some("high".into()),
        cli: Some("claude".into()),
        project: Some("ai".into()),
        role: Some("software-engineer".into()),
        subject: Some("AI-118".into()),
        window: Some(CompactWindow {
            tokens: 200_000,
            set: true,
        }),
        compactions: vec![Compaction {
            at: TO - 2 * HOUR + HOUR / 2,
            tokens: Some((190_000, 12_000)),
        }],
    };
    let search = format!("?session={SE1}");
    let url = format!("/api/usage?session={SE1}");
    let mut harness = opened(&search, &url, body(&usage(Some(Section::Ready(head)))));
    assert_eq!(harness.state().status().view, "session");
    harness.get_by_label("セッション ai-118-swe.1");
    harness.get_by_label("model claude-opus-5-5 · effort high");
    harness.get_by_label("tpm.role: software-engineer");
    harness.get_by_label("班 ai · 役割 software-engineer · 課題 AI-118");
    // 文脈の伸びの図: いちばん大きい数と要約の回数、図、線の見方（窓の在るセッション）。
    harness.get_by_label("いちばん大きい 150.0 K tokens・要約 1 回");
    harness.get_by_label("文脈の伸びの図（いちばん大きい 150.0 K tokens）");
    assert!(
        harness
            .query_by_label_contains("赤い線: 自動の圧縮の窓")
            .is_some()
    );
    // セッションの画面の既定の期間は 30 日。班の札は出さない。
    let chosen = |label: &str| harness.get_by_label(label).accesskit_node().toggled();
    assert_eq!(chosen("30 日"), Some(egui::accesskit::Toggled::True));
    assert_eq!(chosen("24 時間"), Some(egui::accesskit::Toggled::False));
    assert!(harness.query_by_label("みな").is_none());
    harness.get_by_label("← 夜の計器盤へ戻る").click();
    harness.run();
    assert_eq!(
        harness.state_mut().take_effects()[0],
        Effect::Push("/".into())
    );
}

#[test]
fn セッションの頭を読めなくても_行は出す() {
    let why = Section::Failed(Text::new("session-unknown"));
    let mut app = App::new(Lang::Ja, &format!("?session={SE1}"));
    let url = format!("/api/usage?session={SE1}");
    common::answer_fetch(&mut app, &url, body(&usage(Some(why))));
    let harness = harness(app);
    harness.get_by_label(
        "セッションの名とラベルを読めません（castlist にそのセッションはありません）",
    );
    harness.get_by_label("$27.19");
    // 文脈の伸びの図は行から描く。窓と要約は頭から読むので、無い。
    harness.get_by_label("いちばん大きい 150.0 K tokens・要約 0 回");
    assert!(
        harness
            .query_by_label_contains("赤い線: 自動の圧縮の窓")
            .is_none()
    );
}
