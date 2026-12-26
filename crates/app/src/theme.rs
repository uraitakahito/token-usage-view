//! 画面の色と、egui の見た目の決まり（暗い地だけ）。入口の style の地の色（`crates/server/web-src/app.css`）も、同じ色。
use egui::{Color32, Context, FontId, Stroke, TextStyle, Theme, Vec2, vec2};

/// 地。入口の style（`crates/server/web-src/app.css` の `background`）と同じ色。
pub const BG: Color32 = Color32::from_rgb(13, 16, 22);
/// 盤（上の帯）。
pub const PANEL: Color32 = Color32::from_rgb(20, 24, 32);
/// 部品（押せる物の地）。
pub const CARD: Color32 = Color32::from_rgb(28, 33, 44);
/// 線。
pub const LINE: Color32 = Color32::from_rgb(48, 56, 72);
/// 字。
pub const FG: Color32 = Color32::from_rgb(226, 232, 242);
/// 控えめな字。
pub const MUTE: Color32 = Color32::from_rgb(138, 148, 166);
/// 押せる字。青は、押すと何かが起きる物だけに使う。
pub const ACCENT: Color32 = Color32::from_rgb(86, 168, 255);

/// 見た目を決める（起こす時に 1 度）。
pub fn apply(ctx: &Context) {
    ctx.set_theme(Theme::Dark);
    ctx.all_styles_mut(|style| {
        let visuals = &mut style.visuals;
        visuals.panel_fill = PANEL;
        visuals.window_fill = PANEL;
        visuals.extreme_bg_color = BG;
        visuals.override_text_color = Some(FG);
        visuals.hyperlink_color = ACCENT;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        visuals.widgets.inactive.weak_bg_fill = CARD;
        visuals.widgets.inactive.bg_fill = CARD;
        visuals.selection.bg_fill = ACCENT.gamma_multiply(0.35);
        // 既定は 9 px で、控えめな字（版・注）が読みにくい。
        style
            .text_styles
            .insert(TextStyle::Small, FontId::proportional(11.0));
        style.spacing.item_spacing = Vec2::splat(8.0);
        style.spacing.button_padding = vec2(8.0, 4.0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 相対の輝度（WCAG）。
    fn luminance(color: Color32) -> f32 {
        let channel = |c: u8| {
            let c = f32::from(c) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn 字の色は_どの地の上でも読める() {
        // WCAG AA の、ふつうの大きさの字の線。
        for ground in [BG, PANEL, CARD] {
            for (name, ink) in [("fg", FG), ("mute", MUTE), ("accent", ACCENT)] {
                let ratio = contrast(ink, ground);
                assert!(ratio >= 4.5, "{name} と {ground:?}: {ratio:.2}");
            }
        }
    }
}
