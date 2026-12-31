//! `GET /paper?period=24h|7d|30d&from=&to=&project=<プロジェクト>&session=<id>`: レポート。`/api/usage` と同じ引数を、同じ読み
//! （[`usage::read`]。castlist の行を芯の計算でまとめる）で読み、その答え（[`Usage`]）から HTML と inline の SVG を組んで返す。
//!
//! - wasm も script も使わない。字は DOM に在るので、選んで写せ、ブラウザの検索と印刷が効く（`/paper.css` の `@media print`）。
//! - 頁の頭に 3 つの見方の帯（「概要」・「レポート」・「負荷との比較」）を、URL の引数を引き継ぐ link で置く（「負荷との比較」はセッションを持たないので、
//!   `session` だけは引き継がない）。期間とプロジェクトの link も同じ。
//! - 言語は `Accept-Language` の初めの言葉（[`words::Lang::from_header`]）。字は画面と同じ訳の file から引く。
//! - 引数の誤り（400）と、castlist に聞けない時（503）は、`/api/usage` と同じ状態と型の名（header `X-Amzn-Errortype`）で、
//!   訳を HTML で返す。
//! - CSP は [`crate::PAPER_CSP`]（script を許さず、style は自分の配る `/paper.css` だけ。`style` 属性も許さない）。
mod flow;
pub(crate) mod words;

use std::fmt::Write;
use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use token_usage_view_core::clock;
use token_usage_view_core::number::{self, count, dollars, percent, tokens};
use token_usage_view_core::observatory::PATH as OBSERVATORY;
use token_usage_view_core::period::Period;
use token_usage_view_core::query::{self, Pairs};
use token_usage_view_core::section::Section;
use token_usage_view_core::usage::summary::{Group, Line, Total};
use token_usage_view_core::usage::{Cut, PAPER, PATH, Usage};
use token_usage_view_core::{NAME, VERSION};

use crate::errors::Refusal;
use crate::upstream::Upstreams;
use crate::usage;
use words::{Lang, Words};

/// 表に出すセッションと課題の数（「概要」と同じ。ほかは数だけ）。
const SESSIONS_SHOWN: usize = 15;
const SUBJECTS_SHOWN: usize = 10;

/// URL の引数の並べ方（「概要」と同じ順）。
const ORDER: [&str; 5] = ["session", "period", "from", "to", "project"];

pub async fn paper(
    State(upstreams): State<Arc<Upstreams>>,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    let lang = headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok());
    let words = Words {
        lang: Lang::from_header(lang),
    };
    let pairs = query::parse(uri.query().unwrap_or_default());
    match usage::read(&upstreams, &uri).await {
        Ok(usage) => html(StatusCode::OK, None, &page(&usage, &pairs, words)),
        Err(refusal) => html(
            refusal.status,
            Some(refusal.kind),
            &failed(&refusal, &pairs, words),
        ),
    }
}

/// HTML の答え（誤りなら、`/api/usage` と同じ型の名を header に付ける）。
fn html(status: StatusCode, kind: Option<&'static str>, body: &str) -> Response {
    let mut response = (
        status,
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            ),
            (
                header::CONTENT_SECURITY_POLICY,
                HeaderValue::from_static(crate::PAPER_CSP),
            ),
            // 言葉で中身が替わる。数は聞くたびに読み直す物なので、控えさせない。
            (header::VARY, HeaderValue::from_static("Accept-Language")),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        body.to_owned(),
    )
        .into_response();
    if let Some(kind) = kind {
        response.headers_mut().insert(
            HeaderName::from_static("x-amzn-errortype"),
            HeaderValue::from_static(kind),
        );
    }
    response
}

/// HTML の字にする（`&`・`<`・`>`・`"`・`'` を包む）。
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// 引数 `pairs` の名 `name` を `value` に替えた（`None` は外した）並び。期間を替えると、直に決めた期間（`from`・`to`）も外す。
fn set(pairs: &Pairs, name: &str, value: Option<&str>) -> Pairs {
    let mut out: Pairs = pairs
        .iter()
        .filter(|(n, _)| n != name && !(name == "period" && (n == "from" || n == "to")))
        .cloned()
        .collect();
    if let Some(value) = value {
        out.push((name.to_owned(), value.to_owned()));
    }
    out.sort_by_key(|(n, _)| ORDER.iter().position(|o| o == n));
    out
}

/// 「負荷との比較」へ渡す引数（「負荷との比較」は `session` を受けないので外す）。
fn without_session(pairs: &Pairs) -> Pairs {
    pairs
        .iter()
        .filter(|(n, _)| n != "session")
        .cloned()
        .collect()
}

/// 頁の頭（`<head>` と、上の帯）。
fn head(out: &mut String, pairs: &Pairs, words: Words) {
    let paper = words.t("view-paper");
    let _ = write!(
        out,
        r#"<!doctype html><html lang="{lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{NAME} · {title}</title><link rel="icon" type="image/svg+xml" href="/favicon.svg"><link rel="stylesheet" href="/paper.css"></head><body>"#,
        lang = words.lang.id(),
        title = escape(&paper),
    );
    let _ = write!(
        out,
        r#"<header class="bar"><span class="name">{NAME}</span><span class="version">{version}</span><nav class="views"><a data-view="dashboard" href="{dashboard}">{dashboard_name}</a><a data-view="paper" aria-current="page" href="{paper_url}">{paper}</a><a data-view="observatory" href="{observatory_url}">{observatory}</a></nav></header>"#,
        version = escape(&words.t_with("version", [("version", VERSION.into())])),
        dashboard = escape(&query::url(PATH, pairs)),
        dashboard_name = escape(&words.t("view-dashboard")),
        paper_url = escape(&query::url(PAPER, pairs)),
        paper = escape(&paper),
        observatory_url = escape(&query::url(OBSERVATORY, &without_session(pairs))),
        observatory = escape(&words.t("view-observatory")),
    );
}

/// 期間の名。
fn period_name(period: Period, words: Words) -> String {
    match period {
        Period::Day => words.t("period-24h"),
        Period::Week => words.t("period-7d"),
        Period::Month => words.t("period-30d"),
    }
}

/// link 1 つ（選んだ物は `aria-current`）。
fn chip(out: &mut String, href: &str, label: &str, chosen: bool) {
    let current = if chosen {
        r#" aria-current="true""#
    } else {
        ""
    };
    let _ = write!(
        out,
        r#"<a class="chip" href="{}"{current}>{}</a>"#,
        escape(href),
        escape(label)
    );
}

/// 期間とプロジェクトの link（セッションのレポートは期間だけ）。
fn filters(out: &mut String, usage: &Usage, pairs: &Pairs, words: Words) {
    out.push_str(r#"<nav class="filters"><span class="label">"#);
    out.push_str(&escape(&words.t("filter-period")));
    out.push_str("</span>");
    for period in Period::ALL {
        let href = query::url(PAPER, &set(pairs, "period", Some(period.as_str())));
        chip(
            out,
            &href,
            &period_name(period, words),
            usage.period == Some(period),
        );
    }
    if usage.session.is_none() {
        out.push_str(r#"<span class="label">"#);
        out.push_str(&escape(&words.t("filter-project")));
        out.push_str("</span>");
        let all = query::url(PAPER, &set(pairs, "project", None));
        chip(out, &all, &words.t("project-all"), usage.project.is_none());
        let mut names: Vec<&str> = usage
            .tally
            .projects
            .iter()
            .map(|p| p.name.as_str())
            .collect();
        // 候補に無い今のプロジェクトも出す（期間を替えても、選んだプロジェクトが消えないように）。
        if let Some(current) = usage.project.as_deref().filter(|c| !names.contains(c)) {
            names.push(current);
        }
        for name in names {
            let href = query::url(PAPER, &set(pairs, "project", Some(name)));
            chip(out, &href, name, usage.project.as_deref() == Some(name));
        }
    }
    out.push_str("</nav>");
}

/// 前の期間との差の字（前の期間が無ければ無い）。
fn change(usage: &Usage, words: Words) -> Option<String> {
    match usage.previous.as_ref()? {
        Section::Ready(previous) => Some(
            match number::change(usage.tally.total.cost, previous.total.cost) {
                Some(rate) => {
                    words.t_with("change", [("change", number::signed_percent(rate).into())])
                }
                None => words.t("change-none"),
            },
        ),
        Section::Failed(_) => Some(words.t("change-unread")),
    }
}

/// 頭: 大きな字のコスト・数の行・前の期間との差・トークンの内訳。
fn lead(out: &mut String, usage: &Usage, words: Words) {
    let total = &usage.tally.total;
    let period = usage
        .period
        .map_or_else(|| words.t("period-chosen"), |p| period_name(p, words));
    let span = words.t_with(
        "period-custom",
        [
            ("from", clock::short(usage.window.from).into()),
            ("to", clock::short(usage.window.to).into()),
        ],
    );
    out.push_str(r#"<div class="lead">"#);
    if let Some(head) = &usage.session {
        match head {
            Section::Ready(head) => {
                let _ = write!(
                    out,
                    r#"<p class="session">{}</p>"#,
                    escape(&words.t_with("session-title", [("name", head.name.clone().into())]))
                );
            }
            Section::Failed(why) => {
                let _ = write!(
                    out,
                    r#"<p class="warn">{}</p>"#,
                    escape(&words.t_with("session-unread", [("why", words.text(why).into())]))
                );
            }
        }
    }
    let _ = write!(
        out,
        r#"<p class="kicker">{} · {}</p><h1 class="amount" data-micro-usd="{}">{}</h1>"#,
        escape(&words.t_with("card-cost", [("period", period.into())])),
        escape(&span),
        total.cost,
        escape(&dollars(total.cost)),
    );
    let _ = write!(
        out,
        r#"<p class="sub">{}</p>"#,
        escape(&words.t_with(
            "paper-summary",
            [
                ("tokens", tokens(total.tokens.total()).into()),
                ("sessions", count(int(total.sessions)).into()),
                ("requests", count(total.requests).into()),
            ],
        ))
    );
    if let Some(change) = change(usage, words) {
        let _ = write!(out, r#"<p class="change">{}</p>"#, escape(&change));
    }
    breakdown(out, total, words);
    out.push_str("</div>");
}

fn int(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// トークンの内訳（cache の読みには、入力の側のうちの割合を添える）。
fn breakdown(out: &mut String, total: &Total, words: Words) {
    let read = tokens(total.tokens.cache_read);
    let read = match total.tokens.cache_read_share() {
        Some(share) => words.t_with(
            "paper-share",
            [("value", read.into()), ("share", percent(share).into())],
        ),
        None => read,
    };
    let _ = write!(
        out,
        r#"<h2>{}</h2><dl class="breakdown">"#,
        escape(&words.t("paper-breakdown"))
    );
    for (name, value) in [
        (words.t("token-cache-read"), read),
        (
            words.t("token-cache-write"),
            tokens(total.tokens.cache_write()),
        ),
        (words.t("token-input"), tokens(total.tokens.input)),
        (words.t("token-output"), tokens(total.tokens.output)),
    ] {
        let _ = write!(out, "<dt>{}</dt><dd>{}</dd>", escape(&name), escape(&value));
    }
    out.push_str("</dl>");
}

/// 表 1 つ（頭の行と、字の行。`numbers` 番目より後の列は数で、右に寄せる）。
fn table(out: &mut String, title: &str, heads: &[String], numbers: usize, rows: &[Vec<String>]) {
    let _ = write!(
        out,
        r"<section><h2>{}</h2><table><thead><tr>",
        escape(title)
    );
    for (i, head) in heads.iter().enumerate() {
        let class = if i >= numbers { r#" class="num""# } else { "" };
        let _ = write!(out, "<th{class}>{}</th>", escape(head));
    }
    out.push_str("</tr></thead><tbody>");
    for row in rows {
        out.push_str("<tr>");
        for (i, cell) in row.iter().enumerate() {
            let class = if i >= numbers { r#" class="num""# } else { "" };
            let _ = write!(out, "<td{class}>{}</td>", escape(cell));
        }
        out.push_str("</tr>");
    }
    out.push_str("</tbody></table>");
}

/// 表の終わり: 出さなかった数と、行が無い時の注。
fn table_end(out: &mut String, all: usize, shown: usize, words: Words) {
    if all > shown {
        let _ = write!(
            out,
            r#"<p class="note">{}</p>"#,
            escape(&words.t_with("more-rows", [("n", (all - shown).into())]))
        );
    }
    if all == 0 {
        let _ = write!(
            out,
            r#"<p class="note">{}</p>"#,
            escape(&words.t("chart-empty"))
        );
    }
    out.push_str("</section>");
}

/// 名（無ければ「（無し）」）。
fn or_none(name: Option<&String>, words: Words) -> String {
    name.cloned().unwrap_or_else(|| words.t("none"))
}

/// 役割ごと・課題ごとの表。
fn groups(
    out: &mut String,
    title: &str,
    first: String,
    groups: &[Group],
    shown: usize,
    words: Words,
) {
    let heads = [
        first,
        words.t("paper-col-sessions"),
        words.t("paper-col-requests"),
        words.t("card-tokens"),
        words.t("col-cost"),
    ];
    let rows: Vec<Vec<String>> = groups
        .iter()
        .take(shown)
        .map(|g| {
            vec![
                or_none(g.name.as_ref(), words),
                count(int(g.sessions)),
                count(g.requests),
                tokens(g.tokens.total()),
                dollars(g.cost),
            ]
        })
        .collect();
    table(out, title, &heads, 1, &rows);
    table_end(out, groups.len(), shown, words);
}

/// model ごとの表（コストの移りの図と同じ束ね）。
fn models(out: &mut String, usage: &Usage, words: Words) {
    let total = usage.tally.total.cost;
    let heads = [
        words.t("paper-col-model"),
        words.t("col-cost"),
        words.t("paper-col-share"),
    ];
    let rows: Vec<Vec<String>> = usage
        .tally
        .models
        .iter()
        .map(|m| {
            #[allow(clippy::cast_precision_loss)]
            let share = if total > 0 {
                percent(m.cost as f64 / total as f64)
            } else {
                "–".to_owned()
            };
            vec![
                m.name.clone().unwrap_or_else(|| words.t("model-other")),
                dollars(m.cost),
                share,
            ]
        })
        .collect();
    table(out, &words.t("paper-models-title"), &heads, 1, &rows);
    let all = usage.tally.models.len();
    table_end(out, all, all, words);
}

/// セッションごとの表。
fn sessions(out: &mut String, lines: &[Line], words: Words) {
    let heads = [
        words.t("col-session"),
        words.t("col-subject"),
        words.t("col-model"),
        words.t("token-input"),
        words.t("token-cache-read"),
        words.t("token-cache-write"),
        words.t("token-output"),
        words.t("col-cost"),
    ];
    let rows: Vec<Vec<String>> = lines
        .iter()
        .take(SESSIONS_SHOWN)
        .map(|line| {
            let model = line.model.clone().unwrap_or_else(|| words.t("none"));
            let setting = match &line.effort {
                Some(effort) => format!("{model} · {effort}"),
                None => model,
            };
            vec![
                line.name.clone().unwrap_or_else(|| line.id.clone()),
                or_none(line.subject.as_ref(), words),
                setting,
                tokens(line.tokens.input),
                tokens(line.tokens.cache_read),
                tokens(line.tokens.cache_write()),
                tokens(line.tokens.output),
                dollars(line.costs.cost),
            ]
        })
        .collect();
    table(out, &words.t("paper-sessions-title"), &heads, 3, &rows);
    table_end(out, lines.len(), SESSIONS_SHOWN, words);
}

/// 読んだ時刻と、読み切れなかった訳。
fn notes(out: &mut String, usage: &Usage, words: Words) {
    out.push_str(r#"<footer class="notes"><p>"#);
    out.push_str(&escape(
        &words.t_with("as-of", [("time", clock::local(usage.as_of).into())]),
    ));
    out.push_str("</p>");
    let read = count(int(usage.read));
    let cut = match usage.cut {
        Some(Cut::Rows) => Some(words.t_with("cut-rows", [("read", read.into())])),
        Some(Cut::Time) => Some(words.t_with("cut-time", [("read", read.into())])),
        None => None,
    };
    let previous_cut = matches!(&usage.previous, Some(Section::Ready(p)) if p.cut.is_some())
        .then(|| words.t("previous-cut"));
    for warn in cut.into_iter().chain(previous_cut) {
        let _ = write!(out, r#"<p class="warn">{}</p>"#, escape(&warn));
    }
    out.push_str("</footer>");
}

/// 読めた時の頁。
fn page(usage: &Usage, pairs: &Pairs, words: Words) -> String {
    let mut out = String::with_capacity(32 * 1024);
    head(&mut out, pairs, words);
    filters(&mut out, usage, pairs, words);
    out.push_str(r#"<main><section class="top">"#);
    lead(&mut out, usage, words);
    let _ = write!(
        out,
        r#"<figure class="flow-figure"><figcaption>{}</figcaption>"#,
        escape(&words.t("paper-flow-title"))
    );
    match flow::figure(&usage.tally, words) {
        Some(svg) => out.push_str(&svg),
        None => {
            let _ = write!(
                out,
                r#"<p class="note">{}</p>"#,
                escape(&words.t("chart-empty"))
            );
        }
    }
    out.push_str(r#"</figure></section><div class="tables">"#);
    let tally = &usage.tally;
    groups(
        &mut out,
        &words.t("roles-title"),
        words.t("paper-col-role"),
        &tally.roles,
        tally.roles.len(),
        words,
    );
    groups(
        &mut out,
        &words.t("subjects-title"),
        words.t("col-subject"),
        &tally.subjects,
        SUBJECTS_SHOWN,
        words,
    );
    models(&mut out, usage, words);
    out.push_str("</div>");
    sessions(&mut out, &tally.sessions, words);
    out.push_str("</main>");
    notes(&mut out, usage, words);
    out.push_str("</body></html>");
    out
}

/// 読めなかった時の頁（引数の誤り・castlist に聞けない、など）。
fn failed(refusal: &Refusal, pairs: &Pairs, words: Words) -> String {
    let mut out = String::with_capacity(4 * 1024);
    head(&mut out, pairs, words);
    let _ = write!(
        out,
        r#"<main class="problem"><p class="kicker">{status}</p><h1>{title}</h1><p class="why">{why}</p></main></body></html>"#,
        status = refusal.status.as_u16(),
        title = escape(&words.t("paper-failed")),
        why = escape(&words.text(&refusal.why)),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 負荷との比較への_link_は_session_を外して引数を引き継ぐ() {
        let pairs =
            query::parse("?session=019a0000-0000-7000-8000-000000000001&period=7d&project=ai");
        assert_eq!(
            query::url(OBSERVATORY, &without_session(&pairs)),
            "/observatory?period=7d&project=ai"
        );
    }

    #[test]
    fn 字は_html_の印を包む() {
        assert_eq!(
            escape(r#"<a href="x">'&'</a>"#),
            "&lt;a href=&quot;x&quot;&gt;&#39;&amp;&#39;&lt;/a&gt;"
        );
    }

    #[test]
    fn 期間を替えると直に決めた期間を外し_引数を同じ順に並べる() {
        let pairs = query::parse("project=ai&from=2026-12-01T00:00:00Z&to=2026-12-02T00:00:00Z");
        assert_eq!(
            query::url(PAPER, &set(&pairs, "period", Some("7d"))),
            "/paper?period=7d&project=ai"
        );
        assert_eq!(
            query::url(PAPER, &set(&pairs, "project", None)),
            "/paper?from=2026-12-01T00:00:00Z&to=2026-12-02T00:00:00Z"
        );
    }
}
