//! `GET /api/observatory?period=24h|7d|30d&from=&to=&project=<プロジェクト>`: 「負荷との比較」。
//! castlist の使用量の行を時刻で束ねたコストとトークン・セッションの帯と、
//! host の負荷の Prometheus の load の点を、1 つの答えで返す（時刻は UNIX の秒。芯の [`observatory`]）。
//!
//! - 引数と期間の決め方・誤り（400）は `/api/usage` と同じ（[`crate::usage::choose`]）。`session` は受けない。
//! - castlist と Prometheus には並べて聞く。期間の行を引けなければ、`/api/usage` と同じ誤りの答え。
//! - load は節（[`Section`]）: Prometheus の設定が無い（`load-unset`）・聞けない・誤りを返した時は、その節だけを訳にして、
//!   ほかの節は 200 で返す。まだ始まっていない期間は聞かず、点の無い load。
//! - 答えは控えない（聞かれるたびに聞き直す）。
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::Uri;
use time::OffsetDateTime;
use token_usage_view_core::clock;
use token_usage_view_core::observatory::{self, Load, Observatory, Range};
use token_usage_view_core::section::Section;
use token_usage_view_core::text::Text;

use crate::errors::Refusal;
use crate::params::Params;
use crate::upstream::{Upstreams, millis};
use crate::usage::{choose, convert};

/// 受ける引数の名。
pub const NAMES: [&str; 4] = ["period", "from", "to", "project"];

pub async fn observatory(
    State(upstreams): State<Arc<Upstreams>>,
    uri: Uri,
) -> Result<Json<Observatory>, Refusal> {
    let params = Params::read(&uri, &NAMES)?;
    let project = params.one("project").map(str::to_owned);
    let now = clock::millis(OffsetDateTime::now_utc());
    let (window, period) = choose(&params, now, false)?;
    let range = Range::of(window);
    let step = observatory::step(range);
    let bin = observatory::bin(range, step);
    let castlist = &upstreams.castlist;
    let load = async {
        let Some(prometheus) = &upstreams.prometheus else {
            return Err(Text::new("load-unset"));
        };
        match observatory::samples(range, step, now.div_euclid(1000)) {
            Some(samples) => prometheus.load(samples).await,
            None => Ok(Load::default()),
        }
    };
    let (rows, load) = tokio::join!(castlist.usage(window, None), load);
    let rows = rows.map_err(|e| e.refusal(castlist.name))?;
    let (as_of, read, cut) = (
        millis(rows.as_of).div_euclid(1000),
        rows.rows.len(),
        rows.cut,
    );
    // 行は 5 万まで在りうるので、ほかの要求を待たせない糸でまとめる。
    let wanted = project.clone();
    let tally = tokio::task::spawn_blocking(move || {
        let (rows, sessions) = convert(&rows);
        observatory::tally(window, bin, &rows, &sessions, wanted.as_deref())
    })
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "負荷との比較の行をまとめられない");
        Refusal::internal()
    })?;
    Ok(Json(Observatory {
        window: range,
        period,
        project,
        step,
        bin,
        as_of,
        read,
        cut,
        tally,
        load: Section::from(load),
    }))
}
