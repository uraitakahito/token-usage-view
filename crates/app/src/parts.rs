//! 画面の小さい部品: 読んだ物の出し方・節の枠・見出しと注・選ぶ札・角を落とした札・斜線の塗り・積んだ帯。
use egui::{
    Color32, CornerRadius, Frame, Label, Margin, Painter, Pos2, Rect, Response, RichText, Sense,
    Shape, Stroke, Ui, Vec2, pos2, vec2,
};
use serde::de::DeserializeOwned;

use crate::i18n::{t, text};
use crate::remote::Remote;
use crate::theme;

/// 読んだ物を出す。まだ無ければ「読み込み中」。読めなければ、訳と「読み直す」（前の答えが在れば、その上に添える）。
/// 読み直すを押したら `true`。
pub fn remote<T: DeserializeOwned>(
    ui: &mut Ui,
    remote: &Remote<T>,
    show: impl FnOnce(&mut Ui, &T),
) -> bool {
    let mut reload = false;
    if let Some(why) = remote.failed() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(text(why)).color(theme::BAD));
            reload = ui.button(t("reload")).clicked();
        });
    }
    if let Some(data) = remote.data() {
        show(ui, data);
    } else if remote.failed().is_none() {
        ui.label(RichText::new(t("loading")).color(theme::MUTE));
    }
    reload
}

/// 節の枠（暗い地と細い線）。
pub fn boxed<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(theme::BOX)
        .stroke(Stroke::new(1.0, theme::LINE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(14))
        .show(ui, add)
        .inner
}

/// 節の見出し。
pub fn heading(ui: &mut Ui, text: String) {
    ui.label(RichText::new(text).size(15.0).strong());
}

/// 注（控えめな字。幅で折り返す）。
pub fn note(ui: &mut Ui, text: String) -> Response {
    let text = RichText::new(text).small().color(theme::MUTE);
    ui.add(Label::new(text).wrap())
}

/// 選ぶ札（丸い枠の字。選んでいれば明るい枠）。押したら `true`。
pub fn chip(ui: &mut Ui, label: String, selected: bool) -> bool {
    let button = egui::Button::selectable(selected, label)
        .corner_radius(CornerRadius::same(12))
        .stroke(Stroke::new(
            1.0,
            if selected { theme::FG } else { theme::LINE },
        ));
    ui.add(button).clicked()
}

/// 角を `cut` だけ落とした八角形の頂点（時計回り）。
pub fn octagon(rect: Rect, cut: f32) -> Vec<Pos2> {
    let (l, r, t, b) = (rect.left(), rect.right(), rect.top(), rect.bottom());
    vec![
        pos2(l + cut, t),
        pos2(r - cut, t),
        pos2(r, t + cut),
        pos2(r, b - cut),
        pos2(r - cut, b),
        pos2(l + cut, b),
        pos2(l, b - cut),
        pos2(l, t + cut),
    ]
}

/// 角を落とした札の枠を描き、中に部品を置く。`lit` は、明るい線で囲む（いちばん大事な札）。
pub fn card(ui: &mut Ui, size: Vec2, lit: bool, add: impl FnOnce(&mut Ui)) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let edge = if lit {
        Stroke::new(1.5, theme::FG)
    } else {
        Stroke::new(1.0, theme::LINE)
    };
    ui.painter()
        .add(Shape::convex_polygon(octagon(rect, 14.0), theme::BOX, edge));
    let inner = rect.shrink2(vec2(22.0, 12.0));
    let builder = egui::UiBuilder::new()
        .max_rect(inner)
        .layout(egui::Layout::top_down(egui::Align::Min));
    // 枠の分は上で取ってあるので、中身は親の置き場を進めない子に置く（`scope_builder` は親の置き場を中身の後ろへ戻す）。
    let mut inside = ui.new_child(builder);
    inside.spacing_mut().item_spacing.y = 2.0;
    add(&mut inside);
}

/// 塗り方（明暗と、斜線の有無）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    Solid(Color32),
    /// 暗い地に、この色の斜線。
    Hatch(Color32),
}

impl Fill {
    /// 凸な多角形 `points` を塗る。
    pub fn paint(self, painter: &Painter, points: &[Pos2]) {
        match self {
            Self::Solid(color) => {
                painter.add(Shape::convex_polygon(points.to_vec(), color, Stroke::NONE));
            }
            Self::Hatch(color) => {
                painter.add(Shape::convex_polygon(
                    points.to_vec(),
                    theme::CARD,
                    Stroke::NONE,
                ));
                hatch(painter, points, Stroke::new(1.5, color), 5.0);
            }
        }
    }

    /// 帯（上の端 `tops` と下の端 `bottoms`。同じ数の点で、左から右へ）を塗る。継ぎ目の出ない 1 つの mesh で塗る
    /// （台形を 1 つずつ塗ると、縁をぼかす分だけ、継ぎ目に細い線が見える）。
    pub fn band(self, painter: &Painter, tops: &[Pos2], bottoms: &[Pos2]) {
        let ground = match self {
            Self::Solid(color) => color,
            Self::Hatch(_) => theme::CARD,
        };
        let mut mesh = egui::Mesh::default();
        for (top, bottom) in tops.iter().zip(bottoms) {
            mesh.colored_vertex(*top, ground);
            mesh.colored_vertex(*bottom, ground);
        }
        for i in 0..tops.len().min(bottoms.len()).saturating_sub(1) {
            #[allow(clippy::cast_possible_truncation)]
            let k = (2 * i) as u32;
            mesh.add_triangle(k, k + 1, k + 2);
            mesh.add_triangle(k + 1, k + 3, k + 2);
        }
        painter.add(Shape::mesh(mesh));
        if let Self::Hatch(color) = self {
            for i in 0..tops.len().min(bottoms.len()).saturating_sub(1) {
                let quad = [tops[i], tops[i + 1], bottoms[i + 1], bottoms[i]];
                hatch(painter, &quad, Stroke::new(1.5, color), 5.0);
            }
        }
    }

    /// 見本の四角（色の見方の印）。
    pub fn swatch(self, ui: &mut Ui) {
        let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
        self.paint(
            ui.painter(),
            &[
                rect.left_top(),
                rect.right_top(),
                rect.right_bottom(),
                rect.left_bottom(),
            ],
        );
    }
}

/// 凸な多角形 `points` の中に、右上がりの斜線を `gap` おきに引く（多角形の外へは出さない）。
pub fn hatch(painter: &Painter, points: &[Pos2], stroke: Stroke, gap: f32) {
    if points.len() < 3 {
        return;
    }
    let n = points.len() as f32;
    let middle = points.iter().fold(Vec2::ZERO, |sum, p| sum + p.to_vec2()) / n;
    let (low, high) = points.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
        (lo.min(p.x + p.y), hi.max(p.x + p.y))
    });
    let (top, bottom) = points.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
        (lo.min(p.y), hi.max(p.y))
    });
    let mut c = low + gap / 2.0;
    while c < high {
        // 線 x + y = c の、枠の上下の端の間。
        let (a, b) = (pos2(c - bottom, bottom), pos2(c - top, top));
        if let Some(segment) = clip(points, middle.to_pos2(), a, b) {
            painter.line_segment(segment, stroke);
        }
        c += gap;
    }
}

/// 線分 `a`→`b` のうち、凸な多角形 `points`（内の点 `inside`）の中の部分（Cyrus–Beck）。
fn clip(points: &[Pos2], inside: Pos2, a: Pos2, b: Pos2) -> Option<[Pos2; 2]> {
    let (mut enter, mut leave) = (0.0f32, 1.0f32);
    let d = b - a;
    for (i, p) in points.iter().enumerate() {
        let q = points[(i + 1) % points.len()];
        let edge = q - *p;
        let mut normal = vec2(-edge.y, edge.x);
        if normal.dot(inside - *p) < 0.0 {
            normal = -normal;
        }
        let start = normal.dot(a - *p);
        let along = normal.dot(d);
        if along.abs() < f32::EPSILON {
            if start < 0.0 {
                return None;
            }
            continue;
        }
        let at = -start / along;
        if along > 0.0 {
            enter = enter.max(at);
        } else {
            leave = leave.min(at);
        }
        if enter > leave {
            return None;
        }
    }
    Some([a + d * enter, a + d * leave])
}

/// 横に積んだ帯（幅 `width`・高さ `height`。`scale` の数を幅いっぱいにする）。数の 0 以下の段は描かない。
pub fn stack(ui: &mut Ui, width: f32, height: f32, scale: i64, parts: &[(i64, Fill)]) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    if scale <= 0 {
        return response;
    }
    let mut x = rect.left();
    for &(n, fill) in parts {
        if n <= 0 {
            continue;
        }
        #[allow(clippy::cast_precision_loss)]
        let w = width * (n as f32 / scale as f32);
        let piece = Rect::from_min_max(
            pos2(x, rect.top()),
            pos2((x + w).min(rect.right()), rect.bottom()),
        );
        fill.paint(
            ui.painter(),
            &[
                piece.left_top(),
                piece.right_top(),
                piece.right_bottom(),
                piece.left_bottom(),
            ],
        );
        x += w;
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 斜線は多角形の中だけに切る() {
        let square = [
            pos2(0.0, 0.0),
            pos2(10.0, 0.0),
            pos2(10.0, 10.0),
            pos2(0.0, 10.0),
        ];
        let inside = pos2(5.0, 5.0);
        let [a, b] = clip(&square, inside, pos2(-5.0, 15.0), pos2(15.0, -5.0)).unwrap();
        assert!((a - pos2(0.0, 10.0)).length() < 1e-4, "{a:?}");
        assert!((b - pos2(10.0, 0.0)).length() < 1e-4, "{b:?}");
        assert_eq!(
            clip(&square, inside, pos2(20.0, 30.0), pos2(30.0, 20.0)),
            None
        );
    }
}
