//! 図 2 つ: model ごとに重ねたコストの移りの図（[`costs`]）と、セッションの文脈の伸びの図（[`context`]）。
//!
//! コストの移りの図は、model は明暗と斜線で分け（色に頼らない）、いちばん上の線と峰の印を引く。
//!
//! 点は刻みの真ん中に置き、隣の点の間を台形（凸な四角）で塗る（egui は凸でない多角形を塗れないため）。
use egui::{Align2, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, pos2, vec2};
use token_usage_view_core::clock;
use token_usage_view_core::number::{dollars, tokens};
use token_usage_view_core::period::{DAY, HOUR, Window};
use token_usage_view_core::usage::context::{CompactWindow, Compaction, Line as LongLine, Peak};
use token_usage_view_core::usage::summary::{ModelCost, Span};

use crate::i18n::{t, t_with};
use crate::parts::Fill;
use crate::theme;

/// 重ねた `i` 番目の model の塗り。
pub fn fill(i: usize) -> Fill {
    let shade = theme::SHADES[i % theme::SHADES.len()];
    if i < theme::SHADES.len() {
        Fill::Solid(shade)
    } else {
        Fill::Hatch(shade)
    }
}

/// 図の model の名（「ほか」は訳した字）。
pub fn model_name(model: &ModelCost) -> String {
    model.name.clone().unwrap_or_else(|| t("model-other"))
}

/// 図を描く（幅は今の幅いっぱい、高さ `height`）。
pub fn costs(
    ui: &mut Ui,
    window: Window,
    step: i64,
    models: &[ModelCost],
    spans: &[Span],
    height: f32,
) {
    let size = vec2(ui.available_width(), height);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let plot = Rect::from_min_max(rect.min + vec2(4.0, 22.0), rect.max - vec2(4.0, 22.0));
    let painter = ui.painter_at(rect);
    let sums: Vec<i64> = spans.iter().map(|s| s.costs.iter().sum()).collect();
    let top = sums.iter().copied().max().unwrap_or(0);
    let line = Stroke::new(1.0, theme::LINE);
    painter.line_segment([plot.left_bottom(), plot.right_bottom()], line);
    if spans.is_empty() || top <= 0 {
        painter.text(
            plot.center(),
            Align2::CENTER_CENTER,
            t("chart-empty"),
            FontId::proportional(13.0),
            theme::MUTE,
        );
        return;
    }
    #[allow(clippy::cast_precision_loss)]
    let x = |at: i64| {
        plot.left() + plot.width() * ((at - window.from) as f32 / window.length().max(1) as f32)
    };
    #[allow(clippy::cast_precision_loss)]
    let y = |cost: i64| plot.bottom() - plot.height() * (cost as f32 / top as f32);
    let middle = |span: &Span| x(span.from + (span.to - span.from) / 2);
    // 刻みごとの、下から積んだ高さ（[刻み][model]）。
    let heights: Vec<Vec<i64>> = spans
        .iter()
        .map(|span| {
            let mut sum = 0i64;
            span.costs
                .iter()
                .map(|cost| {
                    sum = sum.saturating_add(*cost);
                    sum
                })
                .collect()
        })
        .collect();
    let points: Vec<f32> = spans.iter().map(middle).collect();
    for layer in 0..models.len() {
        let below = |k: usize| if layer == 0 { 0 } else { heights[k][layer - 1] };
        let tops: Vec<Pos2> = (0..spans.len())
            .map(|k| pos2(points[k], y(heights[k][layer])))
            .collect();
        let bottoms: Vec<Pos2> = (0..spans.len())
            .map(|k| pos2(points[k], y(below(k))))
            .collect();
        fill(layer).band(&painter, &tops, &bottoms);
    }
    // いちばん上の線と、峰の印。
    let outline: Vec<Pos2> = points
        .iter()
        .zip(&sums)
        .map(|(&px, &s)| pos2(px, y(s)))
        .collect();
    painter.add(egui::Shape::line(
        outline.clone(),
        Stroke::new(1.5, theme::FG),
    ));
    if let Some((peak, _)) = sums
        .iter()
        .enumerate()
        .max_by_key(|(i, s)| (**s, usize::MAX - i))
    {
        let at = outline[peak];
        painter.circle_filled(at, 4.0, theme::FG);
        let per = if step >= DAY {
            t("per-day")
        } else {
            t("per-hour")
        };
        let label = t_with(
            "chart-peak",
            [("cost", dollars(sums[peak]).into()), ("per", per.into())],
        );
        let align = if at.x > plot.center().x {
            Align2::RIGHT_BOTTOM
        } else {
            Align2::LEFT_BOTTOM
        };
        painter.text(
            at - vec2(0.0, 8.0),
            align,
            label,
            FontId::proportional(12.0),
            theme::FG,
        );
    }
    // 目盛り（5 つほど）。
    let every = spans.len().div_ceil(5).max(1);
    for (n, span) in spans.iter().step_by(every).enumerate() {
        let text = if step >= DAY {
            clock::short(span.from)
                .get(..5)
                .unwrap_or_default()
                .to_owned()
        } else {
            clock::short(span.from)
                .get(6..)
                .unwrap_or_default()
                .to_owned()
        };
        // 初めの目盛りは、左の端で切れないように左に揃える。
        let (at, align) = if n == 0 {
            (
                pos2(middle(span).max(plot.left()) - 2.0, plot.bottom() + 6.0),
                Align2::LEFT_TOP,
            )
        } else {
            (pos2(middle(span), plot.bottom() + 6.0), Align2::CENTER_TOP)
        };
        painter.text(at, align, text, FontId::proportional(11.0), theme::MUTE);
    }
    // 重ねると、その刻みの model ごとのコスト。
    if let Some(hover) = response.hover_pos() {
        let near = points
            .iter()
            .enumerate()
            .min_by(|a, b| (a.1 - hover.x).abs().total_cmp(&(b.1 - hover.x).abs()))
            .map(|(i, _)| i);
        if let Some(i) = near {
            painter.line_segment(
                [pos2(points[i], plot.top()), pos2(points[i], plot.bottom())],
                Stroke::new(1.0, theme::MUTE),
            );
            response.on_hover_ui(|ui| {
                ui.label(format!(
                    "{} – {}",
                    clock::short(spans[i].from),
                    clock::short(spans[i].to)
                ));
                for (model, cost) in models.iter().zip(&spans[i].costs) {
                    ui.label(format!("{}: {}", model_name(model), dollars(*cost)));
                }
            });
        }
    }
}

/// 文脈の伸びの図に描く物（セッション 1 つ）。
pub struct Context<'a> {
    pub peaks: &'a [Peak],
    /// 要約の時刻（期間の内の物）。図には、数の在る間の物だけを描く。
    pub compactions: &'a [Compaction],
    pub window: Option<CompactWindow>,
    /// 長い入力の割増の境。
    pub line: Option<&'a LongLine>,
    /// 割増のリクエストの在った時（時の初め）。
    pub hours: &'a [i64],
}

/// 縦の目盛りの刻み（1・2・5 × 10 の冪で、4 つほど）と、その数。
fn ticks(largest: i64) -> (i64, i64) {
    let largest = largest.max(1);
    let mut step = 1i64;
    loop {
        for times in [1, 2, 5] {
            let candidate = step * times;
            // 切り上げの割り算（i64 の div_ceil は安定していない）。
            let steps = (largest + candidate - 1) / candidate;
            if steps <= 4 {
                return (candidate, steps);
            }
        }
        step *= 10;
    }
}

/// 文脈の伸びの図: 時ごとの、最大の total input tokens の段と、要約の起きた時刻（縦の破線）と、自動の圧縮の窓（赤い実線）・
/// 割増の境（黄の破線）。記録の無い時では線を切り、割増のリクエストの在った時は赤く太く引く。
pub fn context(ui: &mut Ui, chart: &Context<'_>, height: f32) {
    let Context {
        peaks,
        compactions,
        window,
        line,
        hours,
    } = *chart;
    // 数の在る間だけを描く。離れた所の要約まで入れると、線が端に縮む。
    let (Some(first), Some(last)) = (peaks.first(), peaks.last()) else {
        return;
    };
    let (from, to) = (first.at, last.at + HOUR);
    let shown: Vec<&Compaction> = compactions
        .iter()
        .filter(|c| (from..=to).contains(&c.at))
        .collect();
    let largest = peaks.iter().map(|peak| peak.tokens).max().unwrap_or(0);
    let size = vec2(ui.available_width(), height);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let about = t_with("context-about", [("tokens", tokens(largest).into())]);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Image, true, about.clone())
    });
    let painter = ui.painter_at(rect);
    let font = FontId::proportional(11.0);
    // 縦の目盛りは、窓の線と割増の境の線を含める。
    let lines = window
        .map_or(0, |w| w.tokens)
        .max(line.map_or(0, |l| l.tokens));
    let (step, steps) = ticks(largest.max(lines));
    let labels: Vec<_> = (0..=steps)
        .map(|n| painter.layout_no_wrap(tokens(step * n), font.clone(), theme::MUTE))
        .collect();
    let gutter = labels.iter().map(|l| l.size().x).fold(0.0, f32::max) + 8.0;
    let area = Rect::from_min_max(rect.min + vec2(gutter, 8.0), rect.max - vec2(8.0, 20.0));
    #[allow(clippy::cast_precision_loss)]
    let x = |at: i64| area.left() + area.width() * ((at - from) as f32 / (to - from).max(1) as f32);
    let top = step * steps;
    #[allow(clippy::cast_precision_loss)]
    let y = |value: i64| area.bottom() - area.height() * (value as f32 / top as f32);
    for (n, label) in (0i64..).zip(labels) {
        let at = y(step * n);
        let ink = if n == 0 { theme::MUTE } else { theme::LINE };
        painter.hline(area.x_range(), at, Stroke::new(1.0, ink));
        let corner = pos2(
            area.left() - 8.0 - label.size().x,
            at - label.size().y / 2.0,
        );
        painter.galley(corner, label, theme::MUTE);
    }
    painter.text(
        pos2(area.left(), area.bottom() + 4.0),
        Align2::LEFT_TOP,
        clock::short(from),
        font.clone(),
        theme::MUTE,
    );
    painter.text(
        pos2(area.right(), area.bottom() + 4.0),
        Align2::RIGHT_TOP,
        clock::short(to),
        font.clone(),
        theme::MUTE,
    );
    let dashed = |ends: [Pos2; 2], color| {
        painter.extend(Shape::dashed_line(&ends, Stroke::new(1.0, color), 4.0, 3.0));
    };
    // 名は、線の上に入らなければ（線が図の上の端に在る時）、線の下に書く。
    let above = |at: f32, name_height: f32| {
        let top = at - name_height - 1.0;
        if top < rect.top() { at + 2.0 } else { top }
    };
    // 窓と境の名は、段の線と要約の破線に隠れないよう、みな描いた後に地を敷いて描く。
    let mut window_name = None;
    if let Some(window) = window {
        let at = y(window.tokens);
        painter.hline(area.x_range(), at, Stroke::new(1.5, theme::BAD));
        let amount = tokens(window.tokens);
        // 渡していないセッションの窓は推しなので、名で分ける。
        let name = if window.set {
            t_with("context-window", [("tokens", amount.into())])
        } else {
            t_with("context-window-default", [("tokens", amount.into())])
        };
        let name = painter.layout_no_wrap(name, font.clone(), theme::BAD);
        let corner = pos2(area.right() - name.size().x, above(at, name.size().y));
        window_name = Some((corner, name));
    }
    let mut long_name = None;
    if let Some(line) = line {
        let at = y(line.tokens);
        dashed([pos2(area.left(), at), pos2(area.right(), at)], theme::WARN);
        let name = t_with(
            "context-line",
            [
                ("tokens", tokens(line.tokens).into()),
                ("model", line.model.clone().into()),
            ],
        );
        let name = painter.layout_no_wrap(name, font.clone(), theme::WARN);
        long_name = Some((pos2(area.left() + 4.0, above(at, name.size().y)), name));
    }
    for run in peaks.chunk_by(|a, b| a.at + HOUR == b.at) {
        let points = run.iter().flat_map(|peak| {
            let y = y(peak.tokens);
            [pos2(x(peak.at), y), pos2(x(peak.at + HOUR), y)]
        });
        painter.add(Shape::line(
            points.collect(),
            Stroke::new(2.0, theme::ACCENT),
        ));
        for peak in run.iter().filter(|peak| hours.contains(&peak.at)) {
            let y = y(peak.tokens);
            let ends = [pos2(x(peak.at), y), pos2(x(peak.at + HOUR), y)];
            painter.line_segment(ends, Stroke::new(3.0, theme::BAD));
        }
    }
    for compaction in &shown {
        let x = x(compaction.at);
        dashed([pos2(x, area.top()), pos2(x, area.bottom())], theme::MUTE);
    }
    for (corner, name, color) in [
        long_name.map(|(c, n)| (c, n, theme::WARN)),
        window_name.map(|(c, n)| (c, n, theme::BAD)),
    ]
    .into_iter()
    .flatten()
    {
        let ground = Rect::from_min_size(corner, name.size()).expand(1.0);
        painter.rect_filled(ground, 2.0, theme::BOX);
        painter.galley(corner, name, color);
    }
    let Some(at) = response.hover_pos() else {
        return;
    };
    let near = |c: &&&Compaction| (x(c.at) - at.x).abs() < 4.0;
    let tip = if let Some(compaction) = shown.iter().find(near) {
        let head = match compaction.tokens {
            Some((before, after)) => t_with(
                "context-compacted",
                [
                    ("before", tokens(before).into()),
                    ("after", tokens(after).into()),
                ],
            ),
            None => t("context-compacted-plain"),
        };
        Some([head, clock::local(compaction.at)])
    } else {
        let inside = |peak: &&Peak| (x(peak.at)..=x(peak.at + HOUR)).contains(&at.x);
        peaks
            .iter()
            .find(inside)
            .map(|peak| [tokens(peak.tokens), clock::short(peak.at)])
    };
    if let Some([value, head]) = tip {
        response.on_hover_ui_at_pointer(|ui| {
            ui.label(RichText::new(value).size(15.0));
            ui.label(RichText::new(head).small().color(theme::MUTE));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::ticks;

    #[test]
    fn 縦の目盛りは_1_2_5_の刻みで_4_つまで() {
        assert_eq!(ticks(150_000), (50_000, 3));
        assert_eq!(ticks(400_000), (100_000, 4));
        assert_eq!(ticks(410_000), (200_000, 3));
        assert_eq!(ticks(0), (1, 1));
    }
}
