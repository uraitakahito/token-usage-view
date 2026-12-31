//! 使用量の行を、全体・model ごとのコストの移り・役割ごと・課題ごと・セッションごと・コストの流れ（model → 役割 → 課題）にまとめる計算
//! （[`tally`]）。
//!
//! - 期間（`from <= toAt < to`）の外の行は数えない（castlist も同じ窓で返すが、ここでも見る）。
//! - プロジェクト（ラベル `tpm.project`）で絞る時は、絞る前の行からプロジェクトの候補を作る（絞っても候補が減らないように）。
//! - 役割は `tpm.role`、課題は `tpm.subject`。ラベルの無いセッションは「無し」に入れる。
//! - main の API リクエストも subagent のリクエストも、同じセッションの物として足す。
use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use super::labels::{self, project_matches};
use super::long::{self, Long};
use super::{Costs, Row, Session, Tokens};
use crate::clock::OFFSET;
use crate::period::{HOUR, Window};

/// コストの移りの図に、名を出して重ねる model の数（ほかは「ほか」に束ねる）。
pub const MODEL_LAYERS: usize = 5;

/// 全体。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Total {
    /// 行のあるセッションの数。
    pub sessions: usize,
    pub requests: i64,
    pub cost: i64,
    pub tokens: Tokens,
}

/// プロジェクトの候補 1 つ。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    /// 見せる名（folder の終わりの名。ほかのプロジェクトと重なれば path。[`labels::project_names`]）。
    /// 画面は、この名を引数 `project` に渡す。
    pub name: String,
    /// ラベル `tpm.project` の値（project の folder の path）。
    pub path: String,
    /// 期間に行のあるセッションの数。
    pub sessions: usize,
}

/// 図に重ねる model 1 つ。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCost {
    /// model の名。「ほか」（[`MODEL_LAYERS`] より後の model の束ね）なら無い。
    pub name: Option<String>,
    pub cost: i64,
}

/// 図の刻み 1 つ（`from <= toAt < to`）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Span {
    pub from: i64,
    pub to: i64,
    /// model ごとのコスト（[`Tally::models`] の順）。
    pub costs: Vec<i64>,
}

/// 役割か課題ごと。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    /// ラベルの値。無ければ無い。
    pub name: Option<String>,
    pub sessions: usize,
    pub requests: i64,
    pub cost: i64,
    pub tokens: Tokens,
}

/// セッション 1 つ。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub id: String,
    /// 名（castlist が行と一緒に返さなければ無い）。
    pub name: Option<String>,
    pub role: Option<String>,
    pub subject: Option<String>,
    /// コストのいちばん高い model。
    pub model: Option<String>,
    /// いちばん後の行（`toAt` の順）の effort。どの行にも無ければ無い。
    pub effort: Option<String>,
    pub requests: i64,
    pub tokens: Tokens,
    pub costs: Costs,
}

/// コストの流れの 1 筋（model・役割・課題の組ごとのコスト。レポートの帯の図が使う）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Flow {
    /// 行の model（「ほか」に束ねない）。
    pub model: String,
    /// 役割・課題（[`Group`] と同じ決まり。読めなければ無い）。
    pub role: Option<String>,
    pub subject: Option<String>,
    pub cost: i64,
}

/// まとめた物。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tally {
    /// プロジェクトの候補（セッションの多い順、同じなら名の順。絞る前の行から）。
    pub projects: Vec<Choice>,
    pub total: Total,
    /// 期間のコストの内訳。
    pub costs: Costs,
    /// 図に重ねる model（コストの高い順。[`MODEL_LAYERS`] より多ければ、終わりに「ほか」）。
    pub models: Vec<ModelCost>,
    /// 図の刻み（時の順。行の無い刻みも 0 で入れる）。
    pub spans: Vec<Span>,
    /// 役割ごと・課題ごと（コストの高い順、同じなら名の順。「無し」は後ろ）。
    pub roles: Vec<Group>,
    pub subjects: Vec<Group>,
    /// セッションごと（コストの高い順、同じなら名の順。名の無い物は後ろ）。
    pub sessions: Vec<Line>,
    /// コストの流れ（model・役割・課題の組ごと。コストの高い順、同じなら model・役割・課題の名の順。和は `total.cost`）。
    pub flows: Vec<Flow>,
    pub long: Long,
}

/// セッションのプロジェクトの path（ラベル `tpm.project`）。
fn project<'a>(of: &HashMap<&str, &'a Session>, id: &str) -> Option<&'a str> {
    labels::project(&of.get(id)?.labels)
}

/// セッションの役割と課題（[`labels`] の決まり。`ListUsage` の行のセッションは種類が分からないので、種類では分けない）。
pub(crate) fn role<'a>(of: &HashMap<&str, &'a Session>, id: &str) -> Option<&'a str> {
    let session = of.get(id)?;
    labels::role(&session.name, &session.labels)
}

/// 課題の Key の見せる綴り（大小をそろえた鍵ごとに 1 つ。ラベルから取った綴りを、名から読んだ綴りより先に使う）。
pub(crate) fn spellings<'a>(of: &HashMap<&str, &'a Session>) -> HashMap<String, &'a str> {
    let mut out: HashMap<String, (&'a str, bool)> = HashMap::new();
    let mut ids: Vec<&&str> = of.keys().collect();
    ids.sort();
    for id in ids {
        let session = of[*id];
        if let Some((key, labelled)) = labels::subject_from(&session.name, &session.labels, None) {
            let slot = out.entry(labels::fold(key)).or_insert((key, labelled));
            if labelled && !slot.1 {
                *slot = (key, true);
            }
        }
    }
    out.into_iter()
        .map(|(fold, (key, _))| (fold, key))
        .collect()
}

pub(crate) fn subject<'a>(
    of: &HashMap<&str, &'a Session>,
    spelled: &HashMap<String, &'a str>,
    id: &str,
) -> Option<&'a str> {
    let session = of.get(id)?;
    let key = labels::subject(&session.name, &session.labels, None)?;
    Some(spelled.get(&labels::fold(key)).copied().unwrap_or(key))
}

/// 期間の内で、プロジェクト `wanted`（見せる名か path。[`labels::project_matches`]）のセッションの行
/// （プロジェクトが無ければ、期間の内の行みな）。
pub fn pick<'a>(
    window: Window,
    rows: &'a [Row],
    sessions: &[Session],
    wanted: Option<&str>,
) -> Vec<&'a Row> {
    let of: HashMap<&str, &Session> = sessions.iter().map(|s| (s.id.as_str(), s)).collect();
    rows.iter()
        .filter(|row| window.contains(row.to_at))
        .filter(|row| {
            wanted.is_none_or(|wanted| {
                project(&of, &row.session_id).is_some_and(|path| project_matches(path, wanted))
            })
        })
        .collect()
}

/// 期間の内で、プロジェクト `project` の全体だけ（前の期間の差に使う）。
pub fn total(window: Window, rows: &[Row], sessions: &[Session], project: Option<&str>) -> Total {
    sum(&pick(window, rows, sessions, project))
}

fn sum(rows: &[&Row]) -> Total {
    let mut total = Total::default();
    let mut ids = BTreeSet::new();
    for row in rows {
        ids.insert(row.session_id.as_str());
        total.requests = total.requests.saturating_add(row.api_request_count);
        total.cost = total.cost.saturating_add(row.cost);
        total.tokens.add(row.tokens);
    }
    total.sessions = ids.len();
    total
}

/// 行とセッションから、全部をまとめる。`step` は図の刻みの長さ（[`crate::period::step`]）。
pub fn tally(
    window: Window,
    step: i64,
    rows: &[Row],
    sessions: &[Session],
    project: Option<&str>,
) -> Tally {
    let of: HashMap<&str, &Session> = sessions.iter().map(|s| (s.id.as_str(), s)).collect();
    let projects = projects(window, rows, &of);
    let spelled = spellings(&of);
    let picked = pick(window, rows, sessions, project);
    let mut costs = Costs::default();
    for row in &picked {
        costs.add(row);
    }
    let models = models(&picked);
    let spans = spans(window, step, &picked, &models);

    Tally {
        projects,
        total: sum(&picked),
        costs,
        models,
        spans,
        roles: groups(&picked, |row| role(&of, &row.session_id)),
        subjects: groups(&picked, |row| subject(&of, &spelled, &row.session_id)),
        sessions: lines(&picked, &of, &spelled),
        flows: flows(&picked, |row| {
            (
                role(&of, &row.session_id),
                subject(&of, &spelled, &row.session_id),
            )
        }),
        long: long::summarize(&picked),
    }
}

/// プロジェクトの候補（期間の内の行のあるセッションの、ラベル `tpm.project` の path ごと。
/// 見せる名は [`labels::project_names`]）。
pub(crate) fn projects(window: Window, rows: &[Row], of: &HashMap<&str, &Session>) -> Vec<Choice> {
    let mut seen: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for row in rows.iter().filter(|row| window.contains(row.to_at)) {
        if let Some(path) = project(of, &row.session_id) {
            seen.entry(path).or_default().insert(&row.session_id);
        }
    }
    let names = labels::project_names(seen.keys().copied());
    let mut out: Vec<Choice> = seen
        .into_iter()
        .map(|(path, ids)| Choice {
            name: names[path].to_owned(),
            path: path.to_owned(),
            sessions: ids.len(),
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    // 安定な並べ替えなので、同じ数の間は名の順のまま。
    out.sort_by_key(|choice| std::cmp::Reverse(choice.sessions));
    out
}

/// コストの高い順。同じコストなら名の順で、名の無い物を後ろに。
fn by_cost<T>(items: &mut [T], cost: impl Fn(&T) -> i64, name: impl Fn(&T) -> Option<&str>) {
    items.sort_by(|a, b| {
        cost(b)
            .cmp(&cost(a))
            .then_with(|| (name(a).is_none(), name(a)).cmp(&(name(b).is_none(), name(b))))
    });
}

/// 図に重ねる model。
fn models(rows: &[&Row]) -> Vec<ModelCost> {
    let mut costs: BTreeMap<&str, i64> = BTreeMap::new();
    for row in rows {
        let cost = costs.entry(row.model.as_str()).or_default();
        *cost = cost.saturating_add(row.cost);
    }
    let mut models: Vec<ModelCost> = costs
        .into_iter()
        .map(|(name, cost)| ModelCost {
            name: Some(name.to_owned()),
            cost,
        })
        .collect();
    by_cost(&mut models, |m| m.cost, |m| m.name.as_deref());
    if models.len() > MODEL_LAYERS {
        let rest = models.split_off(MODEL_LAYERS);
        let cost = rest.iter().fold(0i64, |sum, m| sum.saturating_add(m.cost));
        models.push(ModelCost { name: None, cost });
    }
    models
}

/// 期間を刻みに分け、model ごとのコストを足す。刻みは日本の時刻の境（1 日の刻みなら日本の日の 0 時）に揃え、初めと終わりの刻みは
/// 期間で切る。
fn spans(window: Window, step: i64, rows: &[&Row], models: &[ModelCost]) -> Vec<Span> {
    let step = step.max(HOUR);
    let place: HashMap<&str, usize> = models
        .iter()
        .enumerate()
        .filter_map(|(i, m)| Some((m.name.as_deref()?, i)))
        .collect();
    // 「ほか」は終わりの列。
    let rest = models.len().saturating_sub(1);
    let shift = i64::from(OFFSET.whole_seconds()) * 1000;
    let mut spans = Vec::new();
    let mut from = window.from;
    while from < window.to {
        let next = from + step - (from + shift).rem_euclid(step);
        spans.push(Span {
            from,
            to: next.min(window.to),
            costs: vec![0; models.len()],
        });
        from = next.min(window.to);
    }
    for row in rows {
        // 刻みは時の順に並ぶので、終わりが行の時刻より後の初めの刻み。
        let at = spans.partition_point(|span| span.to <= row.to_at);
        let Some(span) = spans.get_mut(at) else {
            continue;
        };
        let column = place.get(row.model.as_str()).copied().unwrap_or(rest);
        if let Some(cost) = span.costs.get_mut(column) {
            *cost = cost.saturating_add(row.cost);
        }
    }
    spans
}

/// ラベルの値ごと。
fn groups<'a>(rows: &[&'a Row], name: impl Fn(&'a Row) -> Option<&'a str>) -> Vec<Group> {
    let mut sums: BTreeMap<Option<&str>, (BTreeSet<&str>, Group)> = BTreeMap::new();
    for row in rows {
        let (ids, group) = sums.entry(name(row)).or_default();
        ids.insert(&row.session_id);
        group.requests = group.requests.saturating_add(row.api_request_count);
        group.cost = group.cost.saturating_add(row.cost);
        group.tokens.add(row.tokens);
    }
    let mut out: Vec<Group> = sums
        .into_iter()
        .map(|(name, (ids, group))| Group {
            name: name.map(str::to_owned),
            sessions: ids.len(),
            ..group
        })
        .collect();
    by_cost(&mut out, |g| g.cost, |g| g.name.as_deref());
    out
}

/// model・役割・課題の組ごとのコスト。
fn flows<'a>(
    rows: &[&'a Row],
    place: impl Fn(&'a Row) -> (Option<&'a str>, Option<&'a str>),
) -> Vec<Flow> {
    let mut sums: BTreeMap<(&str, Option<&str>, Option<&str>), i64> = BTreeMap::new();
    for row in rows {
        let (role, subject) = place(row);
        let cost = sums.entry((&row.model, role, subject)).or_default();
        *cost = cost.saturating_add(row.cost);
    }
    let mut out: Vec<Flow> = sums
        .into_iter()
        .map(|((model, role, subject), cost)| Flow {
            model: model.to_owned(),
            role: role.map(str::to_owned),
            subject: subject.map(str::to_owned),
            cost,
        })
        .collect();
    // 安定な並べ替えなので、同じコストの間は鍵（model・役割・課題）の順のまま。
    out.sort_by_key(|flow| std::cmp::Reverse(flow.cost));
    out
}

/// セッションごとに足していく物。
#[derive(Default)]
struct LineSum<'a> {
    requests: i64,
    tokens: Tokens,
    costs: Costs,
    models: BTreeMap<&'a str, i64>,
    /// いちばん後の、effort の在る行の時刻と effort。
    effort: Option<(i64, &'a str)>,
}

fn lines(
    rows: &[&Row],
    of: &HashMap<&str, &Session>,
    spelled: &HashMap<String, &str>,
) -> Vec<Line> {
    let mut sums: BTreeMap<&str, LineSum> = BTreeMap::new();
    for row in rows {
        let sum = sums.entry(row.session_id.as_str()).or_default();
        sum.requests = sum.requests.saturating_add(row.api_request_count);
        sum.tokens.add(row.tokens);
        sum.costs.add(row);
        let cost = sum.models.entry(row.model.as_str()).or_default();
        *cost = cost.saturating_add(row.cost);
        if let Some(effort) = row.effort.as_deref()
            && sum.effort.is_none_or(|(at, _)| at <= row.to_at)
        {
            sum.effort = Some((row.to_at, effort));
        }
    }
    let mut out: Vec<Line> = sums
        .into_iter()
        .map(|(id, sum)| {
            // コストのいちばん高い model（同じなら名の順の初め）。
            let model = sum
                .models
                .iter()
                .fold(None, |best: Option<(&str, i64)>, (name, cost)| match best {
                    Some((_, top)) if top >= *cost => best,
                    _ => Some((name, *cost)),
                })
                .map(|(name, _)| name.to_owned());
            Line {
                id: id.to_owned(),
                name: of.get(id).map(|s| s.name.clone()),
                role: role(of, id).map(str::to_owned),
                subject: subject(of, spelled, id).map(str::to_owned),
                model,
                effort: sum.effort.map(|(_, effort)| effort.to_owned()),
                requests: sum.requests,
                tokens: sum.tokens,
                costs: sum.costs,
            }
        })
        .collect();
    out.sort_by(|a, b| {
        b.costs
            .cost
            .cmp(&a.costs.cost)
            .then_with(|| (a.name.is_none(), &a.name).cmp(&(b.name.is_none(), &b.name)))
            .then_with(|| a.id.cmp(&b.id))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::parse;
    use crate::period::{DAY, Period, previous, step, window};
    use crate::usage::labels::KEY;
    use crate::usage::{PROJECT, Parts, ROLE, SUBJECT};

    fn at(text: &str) -> i64 {
        parse(text).unwrap()
    }

    fn row(session: &str, to_at: &str, model: &str, cost: i64) -> Row {
        Row {
            session_id: session.to_owned(),
            from_at: at(to_at),
            to_at: at(to_at),
            model: model.to_owned(),
            agent: None,
            effort: None,
            api_request_count: 2,
            tokens: Tokens {
                input: 10,
                cache_read: 70,
                cache_write_5m: 5,
                cache_write_1h: 15,
                output: 20,
            },
            cost,
            parts: None,
            peak_total_input_tokens: 0,
            buckets: Vec::new(),
            long: None,
            long_threshold: None,
        }
    }

    fn session(id: &str, labels: &[(&str, &str)]) -> Session {
        Session {
            id: id.to_owned(),
            name: format!("{id}.name"),
            labels: labels
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }

    const AI: &str = "/work/projects/ai";
    const WEB: &str = "/work/projects/web";

    /// 本物の形のラベル: プロジェクトは folder の path。開発者は tpm.subject が無く tpm.key が課題、tpm は課題をまたぐ。
    fn sessions() -> Vec<Session> {
        vec![
            session(
                "a",
                &[(PROJECT, AI), (ROLE, "software-engineer"), (KEY, "AI-1")],
            ),
            session("b", &[(PROJECT, AI), (ROLE, "tpm"), (KEY, "tpm/ai")]),
            session(
                "c",
                &[(PROJECT, WEB), (ROLE, "staff-engineer"), (KEY, "W-2.staff")],
            ),
        ]
    }

    #[test]
    fn 課題は_大小をそろえて束ね_ラベルの綴りで見せる() {
        let mut named = session("n", &[(PROJECT, AI)]);
        "ai-1-swe.1".clone_into(&mut named.name);
        let sessions = vec![
            named,
            session(
                "s",
                &[(PROJECT, AI), (ROLE, "staff-engineer"), (SUBJECT, "AI-1")],
            ),
        ];
        let rows = [
            row("n", "2026-12-26T09:00:00Z", "claude-opus-5-5", 300),
            row("s", "2026-12-26T09:00:00Z", "claude-opus-5-5", 100),
        ];
        let t = tally(day(), HOUR, &rows, &sessions, None);
        let subjects: Vec<_> = t
            .subjects
            .iter()
            .map(|g| (g.name.as_deref(), g.sessions, g.cost))
            .collect();
        assert_eq!(subjects, [(Some("AI-1"), 2, 400)]);
        assert!(
            t.sessions
                .iter()
                .all(|line| line.subject.as_deref() == Some("AI-1"))
        );
    }

    /// 2026-12-26 10:00 UTC までの 24 時間。
    fn day() -> Window {
        window(Period::Day, at("2026-12-26T10:00:00Z"))
    }

    #[test]
    fn 全体は_トークンの内訳と_セッションとリクエストの数を足す() {
        let rows = [
            row("a", "2026-12-26T09:00:00Z", "claude-opus-5-5", 3_000_000),
            row("a", "2026-12-26T09:30:00Z", "claude-opus-5-5", 1_000_000),
            row("b", "2026-12-26T08:00:00Z", "claude-sonnet-5-6", 500_000),
        ];
        let t = tally(day(), HOUR, &rows, &sessions(), None);
        assert_eq!(
            (t.total.sessions, t.total.requests, t.total.cost),
            (2, 6, 4_500_000)
        );
        assert_eq!(t.total.tokens.input, 30);
        assert_eq!(t.total.tokens.cache_write(), 60);
        assert_eq!(t.total.tokens.total(), 360);
        // 入力の側（10 + 70 + 20）のうち、cache の読みは 70。
        assert_eq!(t.total.tokens.cache_read_share(), Some(0.7));
        assert_eq!(Tokens::default().cache_read_share(), None);
    }

    #[test]
    fn 期間の境は_初めを含み_終わりを含まない() {
        let w = day();
        let rows = [
            row("a", "2026-12-25T10:00:00Z", "m", 1),
            row("a", "2026-12-25T09:59:59.999Z", "m", 10),
            row("a", "2026-12-26T09:59:59.999Z", "m", 100),
            row("a", "2026-12-26T10:00:00Z", "m", 1000),
        ];
        let t = tally(w, HOUR, &rows, &sessions(), None);
        assert_eq!(t.total.cost, 101);
        // 初めの刻みと終わりの刻みに 1 つずつ。
        assert_eq!(t.spans.len(), 24);
        assert_eq!((t.spans[0].costs[0], t.spans[23].costs[0]), (1, 100));
        assert_eq!(t.spans[0].from, w.from);
        assert_eq!(t.spans[23].to, w.to);
    }

    #[test]
    fn 前の期間の全体は_すぐ前の同じ長さで_プロジェクトで絞る() {
        let w = day();
        let rows = [
            row("a", "2026-12-26T09:00:00Z", "m", 300),
            row("a", "2026-12-25T09:00:00Z", "m", 100),
            row("c", "2026-12-25T08:00:00Z", "m", 50),
            row("b", "2026-12-24T09:00:00Z", "m", 7),
        ];
        // 今が時の境ちょうど（10:00）なので、すぐ前の同じ長さ。
        let before = previous(w, at("2026-12-26T10:00:00Z"));
        assert_eq!(total(before, &rows, &sessions(), None).cost, 150);
        let ai = total(before, &rows, &sessions(), Some("ai"));
        assert_eq!((ai.cost, ai.sessions), (100, 1));
    }

    #[test]
    fn プロジェクトで絞っても_候補は絞る前の行から作る() {
        let rows = [
            row("a", "2026-12-26T09:00:00Z", "m", 3),
            row("b", "2026-12-26T09:00:00Z", "m", 2),
            row("c", "2026-12-26T09:00:00Z", "m", 1),
            // プロジェクトの無いセッション。
            row("z", "2026-12-26T09:00:00Z", "m", 9),
        ];
        let t = tally(day(), HOUR, &rows, &sessions(), Some("web"));
        assert_eq!(t.total.cost, 1);
        assert_eq!(
            t.projects,
            [
                Choice {
                    name: "ai".into(),
                    path: AI.into(),
                    sessions: 2
                },
                Choice {
                    name: "web".into(),
                    path: WEB.into(),
                    sessions: 1
                },
            ]
        );
        let all = tally(day(), HOUR, &rows, &sessions(), None);
        assert_eq!(all.total.cost, 15);
        // path でも絞れる。
        assert_eq!(
            tally(day(), HOUR, &rows, &sessions(), Some(WEB)).total.cost,
            1
        );
    }

    #[test]
    fn 終わりの名が重なるプロジェクトは_path_で見せ_終わりの名ならみな当たる() {
        let mut all = sessions();
        all.push(session("d", &[(PROJECT, "/other/ai")]));
        let rows = [
            row("a", "2026-12-26T09:00:00Z", "m", 3),
            row("d", "2026-12-26T09:00:00Z", "m", 4),
        ];
        let t = tally(day(), HOUR, &rows, &all, None);
        let names: Vec<_> = t.projects.iter().map(|c| c.name.as_str()).collect();
        // 重なるプロジェクトは path で見せる（名の順）。
        assert_eq!(names, ["/other/ai", AI]);
        assert_eq!(tally(day(), HOUR, &rows, &all, Some(AI)).total.cost, 3);
        assert_eq!(tally(day(), HOUR, &rows, &all, Some("ai")).total.cost, 7);
    }

    #[test]
    fn コストの内訳は_欄の在る行を足し_無い行のコストは分けずに持つ() {
        let mut split = row("a", "2026-12-26T09:00:00Z", "m", 1_000);
        split.parts = Some(Parts {
            input: 100,
            output: 400,
            cache_read: 300,
            cache_write_5m: 50,
            cache_write_1h: 150,
        });
        let plain = row("a", "2026-12-26T09:10:00Z", "m", 2_000);
        let t = tally(day(), HOUR, &[split, plain], &sessions(), None);
        let costs = t.sessions[0].costs;
        assert_eq!(costs.cost, 3_000);
        assert_eq!((costs.parts.output, costs.parts.cache_write_1h), (400, 150));
        assert_eq!(costs.unsplit, 2_000);
        assert_eq!(t.costs, costs);
    }

    #[test]
    fn 役割ごと_課題ごと_セッションごと() {
        let mut late = row("a", "2026-12-26T09:30:00Z", "claude-opus-5-5", 50);
        late.effort = Some("high".into());
        let mut early = row("a", "2026-12-26T08:00:00Z", "claude-sonnet-5-6", 400);
        early.effort = Some("low".into());
        let rows = [
            late,
            early,
            row("b", "2026-12-26T09:00:00Z", "claude-opus-5-5", 200),
            row("c", "2026-12-26T09:00:00Z", "claude-opus-5-5", 100),
            row("z", "2026-12-26T09:00:00Z", "claude-opus-5-5", 100),
        ];
        let t = tally(day(), HOUR, &rows, &sessions(), None);
        let roles: Vec<_> = t
            .roles
            .iter()
            .map(|g| (g.name.as_deref(), g.sessions, g.cost))
            .collect();
        assert_eq!(
            roles,
            [
                (Some("software-engineer"), 1, 450),
                (Some("tpm"), 1, 200),
                (Some("staff-engineer"), 1, 100),
                (None, 1, 100)
            ]
        );
        let subjects: Vec<_> = t
            .subjects
            .iter()
            .map(|g| (g.name.as_deref(), g.cost))
            .collect();
        // 課題は tpm.key（メンバーの Key は親）から。tpm は課題をまたぐので無し。
        assert_eq!(
            subjects,
            [(Some("AI-1"), 450), (None, 300), (Some("W-2"), 100)]
        );
        let a = &t.sessions[0];
        assert_eq!(
            (
                a.id.as_str(),
                a.name.as_deref(),
                a.model.as_deref(),
                a.effort.as_deref()
            ),
            ("a", Some("a.name"), Some("claude-sonnet-5-6"), Some("high"))
        );
        assert_eq!(
            (a.role.as_deref(), a.subject.as_deref()),
            (Some("software-engineer"), Some("AI-1"))
        );
        // 行と一緒に名の来なかったセッション。
        assert_eq!(t.sessions.last().unwrap().name, None);
        // コストの流れは、行の model（束ねない）・役割・課題の組ごとで、和は全体のコスト。
        let flows: Vec<_> = t
            .flows
            .iter()
            .map(|f| {
                (
                    f.model.as_str(),
                    f.role.as_deref(),
                    f.subject.as_deref(),
                    f.cost,
                )
            })
            .collect();
        assert_eq!(
            flows,
            [
                (
                    "claude-sonnet-5-6",
                    Some("software-engineer"),
                    Some("AI-1"),
                    400
                ),
                ("claude-opus-5-5", Some("tpm"), None, 200),
                ("claude-opus-5-5", None, None, 100),
                ("claude-opus-5-5", Some("staff-engineer"), Some("W-2"), 100),
                (
                    "claude-opus-5-5",
                    Some("software-engineer"),
                    Some("AI-1"),
                    50
                ),
            ]
        );
        let sum: i64 = t.flows.iter().map(|f| f.cost).sum();
        assert_eq!(sum, t.total.cost);
    }

    #[test]
    fn model_はコストの高い順に_5_つまで出し_ほかは束ねる() {
        let rows: Vec<Row> = (1..=7)
            .map(|n| row("a", "2026-12-26T09:00:00Z", &format!("m{n}"), n))
            .collect();
        let t = tally(day(), HOUR, &rows, &sessions(), None);
        let names: Vec<_> = t.models.iter().map(|m| m.name.as_deref()).collect();
        assert_eq!(
            names,
            [
                Some("m7"),
                Some("m6"),
                Some("m5"),
                Some("m4"),
                Some("m3"),
                None
            ]
        );
        assert_eq!(t.models[5].cost, 3);
        assert_eq!(t.spans[23].costs, [7, 6, 5, 4, 3, 3]);
    }

    #[test]
    fn 日の刻みは日本の日の境に揃える() {
        let w = window(Period::Week, at("2026-12-26T10:00:00Z"));
        assert_eq!(step(w), DAY);
        let rows = [
            row("a", "2026-12-25T14:59:00Z", "m", 1),
            row("a", "2026-12-25T15:00:00Z", "m", 2),
        ];
        let t = tally(w, DAY, &rows, &sessions(), None);
        // 7 日の窓は、日本の 0 時（UTC の 15 時）をまたぐので 8 つの刻み。
        assert_eq!(t.spans.len(), 8);
        assert!(t.spans[1..].iter().all(|s| (s.from + 9 * HOUR) % DAY == 0));
        let i = t
            .spans
            .iter()
            .position(|s| s.from == at("2026-12-25T15:00:00Z"))
            .unwrap();
        assert_eq!((t.spans[i - 1].costs[0], t.spans[i].costs[0]), (1, 2));
    }
}
