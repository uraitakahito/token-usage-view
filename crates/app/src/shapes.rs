//! 役割（ラベル `tpm.role`）の印: 形と色。セッションの相関図（立体で描く図）の役割の形と色に揃え、ここでは平らに描く
//! （director は宝石、tpm は立方体、software-engineer は球、staff-engineer は角錐、tech-lead は円盤、devops-engineer は柱、
//! sustaining-engineer はカプセル、auditor は下向きの角錐。分からない役割は灰の球）。
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

/// 役割。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Director,
    Tpm,
    SoftwareEngineer,
    StaffEngineer,
    TechLead,
    DevopsEngineer,
    SustainingEngineer,
    Auditor,
    Unknown,
}

impl Role {
    /// ラベルの値から。
    pub fn named(name: Option<&str>) -> Self {
        match name {
            Some("director") => Self::Director,
            Some("tpm") => Self::Tpm,
            Some("software-engineer") => Self::SoftwareEngineer,
            Some("staff-engineer") => Self::StaffEngineer,
            Some("tech-lead") => Self::TechLead,
            Some("devops-engineer") => Self::DevopsEngineer,
            Some("sustaining-engineer") => Self::SustainingEngineer,
            Some("auditor") => Self::Auditor,
            _ => Self::Unknown,
        }
    }

    /// 色。TPM・メンバー・Staff は、色の見え方が違う人にも見分けられる組。ほかは、形で見分ける。
    pub fn color(self) -> Color32 {
        match self {
            Self::Tpm => Color32::from_rgb(242, 214, 75),
            // TPM と同じ黄の、濃い方（形は宝石で、TPM の立方体と分ける）。
            Self::Director => Color32::from_rgb(230, 168, 34),
            Self::SoftwareEngineer => Color32::from_rgb(134, 197, 255),
            Self::StaffEngineer => Color32::from_rgb(138, 92, 240),
            Self::TechLead => Color32::from_rgb(224, 85, 159),
            Self::DevopsEngineer => Color32::from_rgb(18, 161, 124),
            Self::SustainingEngineer => Color32::from_rgb(184, 162, 122),
            Self::Auditor => Color32::from_rgb(178, 205, 84),
            Self::Unknown => Color32::from_rgb(138, 147, 163),
        }
    }

    /// 枠 `rect`（正方形）に印を描く。
    pub fn paint(self, painter: &Painter, rect: Rect) {
        let color = self.color();
        let c = rect.center();
        let r = rect.width().min(rect.height()) / 2.0;
        let dark = color.gamma_multiply(0.6);
        let edge = Stroke::new(1.0, dark);
        let at = |x: f32, y: f32| pos2(c.x + x * r, c.y + y * r);
        let poly = |points: Vec<Pos2>, fill: Color32| Shape::convex_polygon(points, fill, edge);
        match self {
            // 宝石: 上の平らな冠と、下の尖り。
            Self::Director => {
                painter.add(poly(
                    vec![at(-0.9, -0.3), at(-0.5, -0.8), at(0.5, -0.8), at(0.9, -0.3)],
                    color,
                ));
                painter.add(poly(
                    vec![at(-0.9, -0.3), at(0.9, -0.3), at(0.0, 0.9)],
                    dark,
                ));
            }
            // 立方体: 前の面と、上と横の面。
            Self::Tpm => {
                painter.add(poly(
                    vec![at(-0.8, -0.4), at(-0.4, -0.8), at(0.8, -0.8), at(0.4, -0.4)],
                    color,
                ));
                painter.add(poly(
                    vec![at(0.4, -0.4), at(0.8, -0.8), at(0.8, 0.4), at(0.4, 0.8)],
                    dark,
                ));
                painter.add(poly(
                    vec![at(-0.8, -0.4), at(0.4, -0.4), at(0.4, 0.8), at(-0.8, 0.8)],
                    color,
                ));
            }
            Self::SoftwareEngineer | Self::Unknown => {
                painter.circle(c, r * 0.85, color, edge);
            }
            Self::StaffEngineer => {
                painter.add(poly(
                    vec![at(0.0, -0.9), at(0.9, 0.8), at(-0.9, 0.8)],
                    color,
                ));
            }
            Self::TechLead => {
                painter.add(Shape::ellipse_filled(c, vec2(r * 0.9, r * 0.45), color));
            }
            Self::DevopsEngineer => {
                let pillar = Rect::from_center_size(c, vec2(r * 0.7, r * 1.8));
                painter.rect_filled(pillar, 2.0, color);
            }
            Self::SustainingEngineer => {
                let capsule = Rect::from_center_size(c, vec2(r * 0.8, r * 1.8));
                painter.rect_filled(capsule, r * 0.4, color);
            }
            Self::Auditor => {
                painter.add(poly(
                    vec![at(-0.9, -0.8), at(0.9, -0.8), at(0.0, 0.9)],
                    color,
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 名から役割を引き_知らない名は分からない() {
        assert_eq!(Role::named(Some("director")), Role::Director);
        assert_eq!(Role::named(Some("auditor")), Role::Auditor);
        assert_eq!(Role::named(Some("human")), Role::Unknown);
        assert_eq!(Role::named(None), Role::Unknown);
    }
}
