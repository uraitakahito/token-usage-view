//! `GET /api/usage?period=24h|7d|30d&from=&to=&project=<プロジェクト>&session=<id>`: 使用量。
//! castlist の行を期間の内でみな引き、芯の計算（[`summary`]）でまとめて返す。
//!
//! - 期間は `period`（既定 `24h`。セッションの画面は既定 `30d`）か、`from` と `to`（RFC 3339。2 つとも。31 日まで）。
//!   2 つの決め方は重ねない。
//! - プロジェクトの引数 `project` は、見せる名（folder の終わりの名）か path（ラベル `tpm.project` の値）。
//!   castlist には渡さず、引いた行をここで絞る（絞ってもプロジェクトの候補が減らないように。[`labels::project_matches`]）。
//! - 「概要」は、前の期間（[`period::previous`]。今の期間の過ぎた分と同じだけ）の行も並べて聞く（差に使う。聞けなければ、そこだけ訳）。
//! - セッションの画面（`session`）は、そのセッションの行（castlist の `ListUsage` の `sessionId`）と、セッションの頭
//!   （`GetSession`）を並べて聞く。頭を引けなくても、行は返す。前の期間は聞かない。頭からは自動の圧縮の窓（ラベルと CLI）と
//!   期間の内の要約の時刻（出来事）を、行からは文脈の伸びの図の分（[`context`]）を作る。
//! - 期間の行を引けなければ、誤りの答え（[`crate::errors::Refusal`]）。答えは控えない（聞かれるたびに聞き直す）。
//! - レポート（`/paper`。[`crate::paper`]）も、同じ引数を [`read`] で読み、同じ答えから描く（2 つの見方の数が揃う）。
use std::collections::BTreeMap;
use std::sync::Arc;

use aws_smithy_types::{Document, Number};
use axum::Json;
use axum::extract::State;
use axum::http::Uri;
use castlist_client::operation::get_session::GetSessionOutput;
use time::OffsetDateTime;
use token_usage_view_core::clock;
use token_usage_view_core::period::{self, MAX_DAYS, Misfit, Period, Window};
use token_usage_view_core::section::Section;
use token_usage_view_core::text::Text;
use token_usage_view_core::usage::context::{self, Compaction, Context};
use token_usage_view_core::usage::labels;
use token_usage_view_core::usage::summary::{self, Tally};
use token_usage_view_core::usage::{
    Bucket, LongCount, Parts, Previous, Row, Session, SessionHead, Tokens, Usage,
};

use crate::errors::Refusal;
use crate::params::{Params, invalid};
use crate::upstream::castlist::{SessionFailure, UsageRows};
use crate::upstream::{Upstreams, millis};

/// 受ける引数の名。
pub const NAMES: [&str; 5] = ["period", "from", "to", "project", "session"];

pub async fn usage(
    State(upstreams): State<Arc<Upstreams>>,
    uri: Uri,
) -> Result<Json<Usage>, Refusal> {
    read(&upstreams, &uri).await.map(Json)
}

/// URL の引数 `uri` の使用量（`/api/usage` の答え）。
pub async fn read(upstreams: &Upstreams, uri: &Uri) -> Result<Usage, Refusal> {
    let params = Params::read(uri, &NAMES)?;
    let project = params.one("project").map(str::to_owned);
    let session = params.session("session")?.map(str::to_owned);
    let now = clock::millis(OffsetDateTime::now_utc());
    let (window, period) = choose(&params, now, session.is_some())?;
    let castlist = &upstreams.castlist;
    let before = period::previous(window, now);
    let previous = async {
        match session {
            // セッションの画面は差を出さない。まだ始まっていない期間（長さ 0）は、比べる物が無いので聞かない。
            Some(_) => None,
            None if before.length() == 0 => None,
            None => Some(castlist.usage(before, None).await),
        }
    };
    let head = async {
        match &session {
            Some(id) => Some(castlist.session(id).await),
            None => None,
        }
    };
    let (rows, previous, head) =
        tokio::join!(castlist.usage(window, session.as_deref()), previous, head);
    let rows = rows.map_err(|e| e.refusal(castlist.name))?;
    let previous = previous.map(|read| {
        Section::from(
            read.map(|read| {
                let (rows, sessions) = convert(&read);
                Previous {
                    window: before,
                    total: summary::total(before, &rows, &sessions, project.as_deref()),
                    cut: read.cut,
                }
            })
            .map_err(|e| e.refusal(castlist.name).why),
        )
    });
    let head = head.map(|head| {
        Section::from(head.map(|out| heading(out, window)).map_err(|e| match e {
            SessionFailure::NotFound => Text::new("session-unknown"),
            SessionFailure::Failed(e) => e.refusal(castlist.name).why,
        }))
    });
    let step = period::step(window);
    let (as_of, read, cut) = (millis(rows.as_of), rows.rows.len(), rows.cut);
    // 行は 5 万まで在りうるので、ほかの要求を待たせない糸でまとめる。
    let wanted = project.clone();
    let one = session.is_some();
    let tally = tokio::task::spawn_blocking(move || -> (Tally, Option<Context>) {
        let (rows, sessions) = convert(&rows);
        let tally = summary::tally(window, step, &rows, &sessions, wanted.as_deref());
        // セッションの画面だけ。行はそのセッションの物（castlist が絞った）なので、期間の内の行をみな使う。
        let context = one.then(|| {
            let inside: Vec<&Row> = rows.iter().filter(|r| window.contains(r.to_at)).collect();
            context::context(&inside)
        });
        (tally, context)
    });
    let (tally, context) = tally.await.map_err(|e| {
        // release の build は panic で process ごと止まるので、ここに来るのは手元と試験だけ。
        tracing::error!(error = %e, "使用量をまとめられない");
        Refusal::internal()
    })?;
    Ok(Usage {
        window,
        period,
        step,
        as_of,
        read,
        cut,
        project,
        session: head,
        previous,
        tally,
        context,
    })
}

/// 期間。`from`・`to` が在れば、それ（期間の名は無い）。無ければ `period`（既定は、「概要」は 24 時間・セッションの画面は 30 日）。
pub(crate) fn choose(
    params: &Params,
    now: i64,
    session: bool,
) -> Result<(Window, Option<Period>), Refusal> {
    let (from, to) = (params.time("from")?, params.time("to")?);
    let named = params.one("period");
    match (from, to) {
        (None, None) => {
            let period = match named {
                Some(text) => Period::parse(text).ok_or_else(|| {
                    invalid(
                        Text::new("params-period").with("known", Period::ALL.map(Period::as_str)),
                    )
                })?,
                None if session => Period::Month,
                None => Period::Day,
            };
            Ok((period::window(period, now), Some(period)))
        }
        (Some(from), Some(to)) if named.is_none() => {
            let window = period::custom(from, to).map_err(|e| {
                invalid(match e {
                    Misfit::NotAfter => Text::new("period-not-after"),
                    Misfit::TooLong => Text::new("period-too-long").with("days", MAX_DAYS),
                })
            })?;
            Ok((window, None))
        }
        _ => Err(invalid(Text::new("params-window"))),
    }
}

/// castlist の型を、芯の型に写す。
pub(crate) fn convert(read: &UsageRows) -> (Vec<Row>, Vec<Session>) {
    let rows = read.rows.iter().map(row).collect();
    let sessions = read
        .sessions
        .iter()
        .map(|s| Session {
            id: s.id.clone(),
            name: s.name.clone(),
            labels: s.labels.clone().into_iter().collect(),
        })
        .collect();
    (rows, sessions)
}

fn row(row: &castlist_client::types::Usage) -> Row {
    let parts = match (
        row.input_cost_micro_usd,
        row.output_cost_micro_usd,
        row.cache_read_cost_micro_usd,
        row.cache_write5m_cost_micro_usd,
        row.cache_write1h_cost_micro_usd,
    ) {
        (
            Some(input),
            Some(output),
            Some(cache_read),
            Some(cache_write_5m),
            Some(cache_write_1h),
        ) => Some(Parts {
            input,
            output,
            cache_read,
            cache_write_5m,
            cache_write_1h,
        }),
        // 1 つでも欠ければ、分けない（在れば 5 つとも在るはずの欄）。
        _ => None,
    };
    Row {
        // 行の在るセッションの id は、castlist を呼ぶ所が確かめてある。
        session_id: row.session_id.clone().unwrap_or_default(),
        from_at: millis(row.from_at),
        to_at: millis(row.to_at),
        model: row.model.clone(),
        agent: row.agent.clone(),
        effort: row.effort.clone(),
        api_request_count: row.api_request_count,
        tokens: Tokens {
            input: row.input_tokens,
            cache_read: row.cache_read_tokens,
            cache_write_5m: row.cache_write5m_tokens,
            cache_write_1h: row.cache_write1h_tokens,
            output: row.output_tokens,
        },
        cost: row.cost_micro_usd,
        parts,
        peak_total_input_tokens: row.peak_total_input_tokens,
        buckets: row
            .buckets
            .iter()
            .map(|b| Bucket {
                bucket: b.bucket,
                api_request_count: b.api_request_count,
                cost: b.cost_micro_usd,
            })
            .collect(),
        // 2 つとも在る行だけを、送り手が数えた行と見る（片方だけの行は、段から数える）。
        long: match (row.long_request_count, row.long_extra_cost_micro_usd) {
            (Some(requests), Some(extra)) => Some(LongCount { requests, extra }),
            _ => None,
        },
        long_threshold: row.long_threshold_tokens,
    }
}

/// セッションの画面の頭。
fn heading(out: GetSessionOutput, window: Window) -> SessionHead {
    let map: BTreeMap<String, String> = out.labels.into_iter().collect();
    // プロジェクト・役割・課題は、「概要」と同じ決まりで読む（人のセッションは課題を持たない）。
    let project = labels::project(&map).map(|path| labels::project_name(path).to_owned());
    let role = labels::role(&out.name, &map).map(str::to_owned);
    let subject = labels::subject(&out.name, &map, Some(&out.kind)).map(str::to_owned);
    let labels: Vec<(String, String)> = map.into_iter().collect();
    let settings = out.current_settings;
    let mut compactions: Vec<Compaction> = out
        .events
        .iter()
        .filter(|event| event.r#type == context::COMPACTED)
        .map(|event| Compaction {
            at: millis(event.received_at),
            tokens: count(&event.detail, "preTokens").zip(count(&event.detail, "postTokens")),
        })
        .filter(|compaction| window.contains(compaction.at))
        .collect();
    compactions.sort_by_key(|compaction| compaction.at);
    SessionHead {
        window: context::compact_window(out.cli.as_deref(), &labels),
        id: out.id,
        name: out.name,
        labels,
        model: settings.as_ref().map(|s| s.model.clone()),
        effort: settings.map(|s| s.effort),
        cli: out.cli,
        project,
        role,
        subject,
        compactions,
    }
}

/// 出来事の詳しい記録（JSON の物）の、名 `name` の数（無い・数でなければ無い）。
fn count(detail: &Document, name: &str) -> Option<i64> {
    let Document::Object(map) = detail else {
        return None;
    };
    match map.get(name)? {
        Document::Number(Number::PosInt(n)) => i64::try_from(*n).ok(),
        Document::Number(Number::NegInt(n)) => Some(*n),
        Document::Number(Number::Float(n)) if n.fract() == 0.0 => Some(*n as i64),
        _ => None,
    }
}
