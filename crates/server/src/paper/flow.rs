//! レポートのコストの流れの図（model → 役割 → 課題 の帯の図）。答えの `tally.flows` から描く inline の SVG。
//!
//! - 列は 3 つ（model・役割・課題）。節（列の中の箱）はコストの高い順に縦に積み、高さはコストに比べる（3 つの列で同じ縮尺）。
//!   model はコストの移りの図と同じ束ね（`tally.models`。5 つまで、ほかは「ほか」）、役割は [`ROLES`] 個・課題は [`SUBJECTS`] 個まで
//!   （`tally.roles`・`tally.subjects` の並びの頭。ほかは「ほか」に束ねる。読めない役割・課題は「（無し）」）。
//! - 帯は節と節を結ぶ 3 次の曲線の面で、太さはコスト。節の中では、相手の節の並びの順に積む。帯ごとに `<title>`（重ねると出る字）を付ける。
//! - 色と線は CSS（`/paper.css`）の class で決める（`style` 属性は書かない）。script は使わない（重ねて光らせるのは CSS の `:hover`）。
use std::collections::BTreeMap;
use std::fmt::Write;

use token_usage_view_core::number::dollars;
use token_usage_view_core::usage::summary::Tally;

use super::escape;
use super::words::Words;

/// 名を出す役割と課題の数（ほかは「ほか」）。
pub const ROLES: usize = 6;
pub const SUBJECTS: usize = 8;

/// 図の大きさ（SVG の座標）。
const WIDTH: f64 = 760.0;
const HEIGHT: f64 = 420.0;
/// 節の幅と、節の間。
const BAR: f64 = 8.0;
const GAP: f64 = 14.0;
/// 列の左の端（model・役割・課題）。
const COLUMNS: [f64; 3] = [0.0, (WIDTH - BAR) / 2.0, WIDTH - BAR];
/// 列ごとの class（色）。
const CLASSES: [&str; 3] = ["model", "role", "subject"];

/// 節 1 つ。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    /// 答えの並びの番号と名（読めない役割・課題は名が無い「（無し）」）。
    Item(usize, Option<String>),
    /// 束ねた残り（「ほか」）。いつも列の終わり。
    Rest,
}

impl Node {
    fn label(&self, words: Words) -> String {
        match self {
            Self::Item(_, Some(name)) => name.clone(),
            Self::Item(_, None) => words.t("none"),
            Self::Rest => words.t("model-other"),
        }
    }
}

/// 名の並び（答えの並びの頭 `keep` 個。無い名は「（無し）」）から、名を節にする物。
fn picker(names: Vec<Option<&str>>, keep: usize) -> impl Fn(Option<&str>) -> Node {
    let kept: Vec<Option<String>> = names
        .into_iter()
        .take(keep)
        .map(|n| n.map(str::to_owned))
        .collect();
    move |name| match kept.iter().position(|k| k.as_deref() == name) {
        Some(i) => Node::Item(i, name.map(str::to_owned)),
        None => Node::Rest,
    }
}

/// 列ごとの節とコスト、段（model → 役割・役割 → 課題）ごとの帯のコスト。
struct Layout {
    columns: [BTreeMap<Node, i64>; 3],
    links: [BTreeMap<(Node, Node), i64>; 2],
}

fn layout(tally: &Tally) -> Layout {
    // model は、コストの移りの図と同じ束ね（名の在る物が 5 つまで。「ほか」は名が無い）。
    let models: Vec<Option<&str>> = tally
        .models
        .iter()
        .filter_map(|m| m.name.as_deref().map(Some))
        .collect();
    let model = picker(models.clone(), models.len());
    let role = picker(
        tally.roles.iter().map(|g| g.name.as_deref()).collect(),
        ROLES,
    );
    let subject = picker(
        tally.subjects.iter().map(|g| g.name.as_deref()).collect(),
        SUBJECTS,
    );
    let mut out = Layout {
        columns: Default::default(),
        links: Default::default(),
    };
    for flow in &tally.flows {
        let nodes = [
            model(Some(&flow.model)),
            role(flow.role.as_deref()),
            subject(flow.subject.as_deref()),
        ];
        for (column, node) in out.columns.iter_mut().zip(&nodes) {
            add(column.entry(node.clone()).or_default(), flow.cost);
        }
        for (stage, links) in out.links.iter_mut().enumerate() {
            let pair = (nodes[stage].clone(), nodes[stage + 1].clone());
            add(links.entry(pair).or_default(), flow.cost);
        }
    }
    out
}

fn add(sum: &mut i64, cost: i64) {
    *sum = sum.saturating_add(cost);
}

/// 置いた節（上の端と高さ）。
struct Placed {
    top: f64,
    height: f64,
    /// 帯を積んだ所（出る側・入る側）。
    out: f64,
    into: f64,
}

/// コストの流れの図（コストが 0 なら `None`）。
pub fn figure(tally: &Tally, words: Words) -> Option<String> {
    let Layout { columns, links } = layout(tally);
    let total: i64 = columns[0].values().sum();
    if total <= 0 {
        return None;
    }
    let most = columns.iter().map(BTreeMap::len).max().unwrap_or(1);
    #[allow(clippy::cast_precision_loss)]
    let scale = (HEIGHT - GAP * (most.saturating_sub(1)) as f64) / total as f64;
    #[allow(clippy::cast_precision_loss)]
    let size = |cost: i64| cost.max(0) as f64 * scale;
    // 列ごとに、節を上から積む（列の高さの残りは、上と下に分ける）。
    let mut placed: [BTreeMap<&Node, Placed>; 3] = Default::default();
    for (column, nodes) in columns.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let used = nodes.values().map(|c| size(*c)).sum::<f64>()
            + GAP * nodes.len().saturating_sub(1) as f64;
        let mut y = (HEIGHT - used) / 2.0;
        for (node, cost) in nodes {
            let height = size(*cost);
            placed[column].insert(
                node,
                Placed {
                    top: y,
                    height,
                    out: y,
                    into: y,
                },
            );
            y += height + GAP;
        }
    }
    let title = words.t("paper-flow-title");
    let mut svg = String::new();
    let _ = write!(
        svg,
        r#"<svg class="flow" viewBox="0 0 {WIDTH} {HEIGHT}" role="img" aria-labelledby="flow-title"><title id="flow-title">{}</title>"#,
        escape(&title)
    );
    // 帯（節より先に描き、節の下に置く）。出る側は相手の節の並び、入る側は元の節の並びで積む（BTreeMap の鍵の順）。
    for (stage, links) in links.iter().enumerate() {
        let (x0, x1) = (COLUMNS[stage] + BAR, COLUMNS[stage + 1]);
        let middle = f64::midpoint(x0, x1);
        for ((from, to), cost) in links {
            let width = size(*cost);
            let y0 = take(&mut placed[stage], from, width, true);
            let y1 = take(&mut placed[stage + 1], to, width, false);
            let _ = write!(
                svg,
                r#"<path class="band {}" d="M{x0:.1} {y0:.1}C{middle:.1} {y0:.1} {middle:.1} {y1:.1} {x1:.1} {y1:.1}L{x1:.1} {b1:.1}C{middle:.1} {b1:.1} {middle:.1} {b0:.1} {x0:.1} {b0:.1}Z"><title>{} → {} {}</title></path>"#,
                CLASSES[stage],
                escape(&from.label(words)),
                escape(&to.label(words)),
                dollars(*cost),
                b0 = y0 + width,
                b1 = y1 + width,
            );
        }
    }
    // 節と名。model と役割の名は節の右、課題の名は節の左に置く。
    for (column, nodes) in columns.iter().enumerate() {
        for (node, cost) in nodes {
            let at = &placed[column][node];
            let x = COLUMNS[column];
            let label = format!("{} {}", node.label(words), dollars(*cost));
            let (text_x, anchor) = if column == 2 {
                (x - 6.0, "end")
            } else {
                (x + BAR + 6.0, "start")
            };
            let _ = write!(
                svg,
                r#"<rect class="node {}" x="{x:.1}" y="{:.1}" width="{BAR}" height="{:.1}"/><text x="{text_x:.1}" y="{:.1}" text-anchor="{anchor}" dominant-baseline="middle">{}</text>"#,
                CLASSES[column],
                at.top,
                at.height.max(1.0),
                at.top + at.height / 2.0,
                escape(&label),
            );
        }
    }
    svg.push_str("</svg>");
    Some(svg)
}

/// 節 `node` の、次の帯の上の端（`out` なら出る側、ほかは入る側）。積んだ所を `width` だけ下げる。
fn take(placed: &mut BTreeMap<&Node, Placed>, node: &Node, width: f64, out: bool) -> f64 {
    let Some(at) = placed.get_mut(node) else {
        return 0.0;
    };
    let slot = if out { &mut at.out } else { &mut at.into };
    let y = *slot;
    *slot += width;
    y
}

#[cfg(test)]
mod tests {
    use token_usage_view_core::usage::summary::{Flow, Group, ModelCost};

    use super::*;
    use crate::paper::words::Lang;

    fn flow(model: &str, role: Option<&str>, subject: Option<&str>, cost: i64) -> Flow {
        Flow {
            model: model.into(),
            role: role.map(Into::into),
            subject: subject.map(Into::into),
            cost,
        }
    }

    fn group(name: Option<&str>) -> Group {
        Group {
            name: name.map(Into::into),
            ..Group::default()
        }
    }

    #[test]
    fn 列ごとのコストの和は_みな全体のコストで_並びの外の名は_ほかに束ねる() {
        let mut tally = Tally {
            models: vec![ModelCost {
                name: Some("opus".into()),
                cost: 0,
            }],
            roles: [Some("swe"), Some("tpm"), None]
                .map(group)
                .into_iter()
                .chain((0..ROLES).map(|n| group(Some(&format!("r{n}")))))
                .collect(),
            subjects: vec![group(Some("AI-1")), group(None)],
            ..Tally::default()
        };
        tally.flows = vec![
            flow("opus", Some("swe"), Some("AI-1"), 500),
            flow("opus", Some("tpm"), None, 200),
            flow("sonnet", None, None, 100),
            flow("opus", Some("r5"), Some("AI-9"), 7),
        ];
        let Layout { columns, links } = layout(&tally);
        for column in &columns {
            assert_eq!(column.values().sum::<i64>(), 807);
        }
        assert_eq!(columns[0][&Node::Rest], 100, "名の無い model は ほか");
        assert_eq!(
            columns[1][&Node::Item(2, None)],
            100,
            "読めない役割は（無し）"
        );
        assert_eq!(
            columns[1][&Node::Rest],
            7,
            "頭の {ROLES} 個の外の役割は ほか"
        );
        assert_eq!(columns[2][&Node::Rest], 7, "並びに無い課題は ほか");
        assert_eq!(
            links[0][&(
                Node::Item(0, Some("opus".into())),
                Node::Item(0, Some("swe".into()))
            )],
            500
        );
        assert_eq!(links[1].values().sum::<i64>(), 807);
        let svg = figure(&tally, Words { lang: Lang::Ja }).unwrap();
        assert!(svg.contains("<title>opus → swe $0.00</title>"), "{svg}");
        assert!(svg.contains(">（無し） $0.00</text>"), "{svg}");
        assert!(!svg.contains("style="), "style 属性を書かない");
    }

    #[test]
    fn コストが_0_なら図を描かない() {
        assert!(figure(&Tally::default(), Words { lang: Lang::Ja }).is_none());
    }
}
