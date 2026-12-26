//! model ごとに重ねた額の移りの図。model は明暗と斜線で分け（色に頼らない）、いちばん上の線と峰の印を引く。
//!
//! 点は刻みの真ん中に置き、隣の点の間を台形（凸な四角）で塗る（egui は凸でない多角形を塗れないため）。
use egui::{Align2, FontId, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use token_usage_view_core::clock;
use token_usage_view_core::number::dollars;
use token_usage_view_core::period::{DAY, Window};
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
    // 重ねると、その刻みの model ごとの額。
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
