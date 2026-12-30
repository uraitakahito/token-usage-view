//! 負荷との比較（`/observatory`）: コストの移り・トークンの移り・host の load の線・セッションの帯を、上から同じ時間の軸で重ねる。右の板に、
//! 指した時刻（図に重ねた所。重ねていなければ、行の在るいちばん後の束ね）のコスト・トークン・load と、その時刻の束ねに行の在った
//! セッション（束ねの中のコストの高い順と、そのコスト）。
//!
//! - 時刻は、答え（`/api/observatory`）のとおり UNIX の秒。字にする時だけミリ秒にする。
//! - コストは 1 時間あたり、トークンは 1 分あたりに直して描く（束ねの長さに依らない数にする。束ねは期間の初めと終わりで短い）。
//! - 色は、セッションの帯だけが役割の色（「概要」の役割の印と同じ）。ほかの段は明暗だけで描き、役割の色と取り違えない。
//! - load の節を読めない時は、その段に訳だけを出す（ほかの段は描く）。
use egui::{Align2, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, pos2, vec2};
use token_usage_view_core::clock;
use token_usage_view_core::number::{dollars, tokens};
use token_usage_view_core::observatory::{Band, Bin, BinSession, Load, Observatory};
use token_usage_view_core::section::Section;

use crate::dashboard::{column, read_notes};
use crate::i18n::{t, t_with, text};
use crate::parts::{Fill, heading, note};
use crate::shapes::Role;
use crate::theme;

/// 帯を出すセッションの数（コストの高い物から。ほかは数だけ）。
pub const BANDS_SHOWN: usize = 24;
/// 右の板の幅。
const SIDE: f32 = 280.0;
/// 段の高さ（見出しの行を除く）。
const COST: f32 = 140.0;
const TOKENS: f32 = 100.0;
const LOAD: f32 = 120.0;
/// セッションの帯 1 行の高さ。
const ROW: f32 = 18.0;
/// 見出しの行・段の間・時刻の目盛りの高さ。
const TITLE: f32 = 20.0;
const GAP: f32 = 12.0;
const AXIS: f32 = 22.0;

/// 秒の時刻を、字にする時のミリ秒に。
fn ms(seconds: i64) -> i64 {
    seconds.saturating_mul(1000)
}

/// 長さ（秒）の字（`60 秒`・`10 分`・`6 時間`）。
fn grain(seconds: i64) -> String {
    if seconds % 3_600 == 0 {
        t_with("grain-hours", [("n", (seconds / 3_600).to_string().into())])
    } else if seconds % 60 == 0 {
        t_with("grain-minutes", [("n", (seconds / 60).to_string().into())])
    } else {
        t_with("grain-seconds", [("n", seconds.to_string().into())])
    }
}

/// 束ねのコストを、1 時間あたりに（100 万分の 1 ドル）。
fn cost_per_hour(bin: &Bin) -> i64 {
    bin.cost.saturating_mul(3_600) / (bin.to - bin.from).max(1)
}

/// 束ねのトークンを、1 分あたりに。
fn tokens_per_minute(bin: &Bin) -> i64 {
    bin.tokens.saturating_mul(60) / (bin.to - bin.from).max(1)
}

/// 時刻 `at` を含む束ね。
fn bin_at(bins: &[Bin], at: i64) -> Option<&Bin> {
    bins.iter().find(|bin| bin.from <= at && at < bin.to)
}

/// 時刻 `at` にいちばん近い load の点（点の間 `step` の内の物だけ）。
fn load_at(load: &Load, at: i64, step: i64) -> Option<f64> {
    load.points
        .iter()
        .min_by_key(|(t, _)| (t - at).abs())
        .filter(|(t, _)| (t - at).abs() <= step)
        .map(|(_, value)| *value)
}

/// 帯を出すセッション（コストの高い [`BANDS_SHOWN`] 個を、答えの順（始まりの順）のまま）。
pub fn shown(bands: &[Band]) -> Vec<&Band> {
    let mut by_cost: Vec<&Band> = bands.iter().collect();
    by_cost.sort_by_key(|band| std::cmp::Reverse(band.cost));
    let kept: Vec<&str> = by_cost
        .iter()
        .take(BANDS_SHOWN)
        .map(|band| band.id.as_str())
        .collect();
    bands
        .iter()
        .filter(|band| kept.contains(&band.id.as_str()))
        .collect()
}

/// 「負荷との比較」の全部。
pub fn show(ui: &mut Ui, obs: &Observatory) {
    ui.horizontal_wrapped(|ui| {
        read_notes(ui, ms(obs.as_of), obs.read, obs.cut);
        note(
            ui,
            t_with(
                "obs-grain",
                [
                    ("bin", grain(obs.bin).into()),
                    ("step", grain(obs.step).into()),
                ],
            ),
        );
    });
    let width = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    let left = (width - SIDE - gap).floor();
    let mut pointed = None;
    ui.horizontal_top(|ui| {
        column(ui, left, |ui| pointed = chart(ui, obs));
        column(ui, width - left - gap, |ui| side(ui, obs, pointed));
    });
    ui.add_space(16.0);
}

/// 図。重ねている時刻を返す。
fn chart(ui: &mut Ui, obs: &Observatory) -> Option<i64> {
    let bands = shown(&obs.tally.sessions);
    #[allow(clippy::cast_precision_loss)]
    let rows = bands.len().max(1) as f32;
    let height = 4.0 * TITLE + COST + TOKENS + LOAD + 3.0 * GAP + rows * ROW + AXIS;
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let about = t_with(
        "obs-about",
        [("sessions", obs.tally.sessions.len().to_string().into())],
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Image, true, about.clone())
    });
    let painter = ui.painter_at(rect);
    let (from, to) = (obs.window.from, obs.window.to);
    let (left, right) = (rect.left() + 2.0, rect.right() - 2.0);
    #[allow(clippy::cast_precision_loss)]
    let x = |at: i64| left + (right - left) * ((at - from) as f32 / (to - from).max(1) as f32);
    let small = FontId::proportional(11.0);
    let title = |y: f32, name: String, top: Option<String>| {
        painter.text(
            pos2(left, y + 2.0),
            Align2::LEFT_TOP,
            name,
            FontId::proportional(13.0),
            theme::FG,
        );
        if let Some(top) = top {
            painter.text(
                pos2(right, y + 3.0),
                Align2::RIGHT_TOP,
                top,
                small.clone(),
                theme::MUTE,
            );
        }
    };
    let empty = |area: Rect, why: String, color| {
        painter.text(
            area.center(),
            Align2::CENTER_CENTER,
            why,
            small.clone(),
            color,
        );
    };
    let mut y = rect.top();
    let mut areas = Vec::new();

    // コストの移り（1 時間あたり）。
    let rates: Vec<i64> = obs.tally.usage.iter().map(cost_per_hour).collect();
    let top = rates.iter().copied().max().unwrap_or(0);
    title(
        y,
        t("obs-cost"),
        (top > 0).then(|| t_with("obs-rate-cost", [("cost", dollars(top).into())])),
    );
    let area = Rect::from_x_y_ranges(left..=right, y + TITLE..=y + TITLE + COST);
    areas.push(area);
    if top > 0 {
        #[allow(clippy::cast_precision_loss)]
        let level = |v: i64| area.bottom() - area.height() * (v as f32 / top as f32);
        let mids: Vec<f32> = obs
            .tally
            .usage
            .iter()
            .map(|b| x(b.from + (b.to - b.from) / 2))
            .collect();
        let tops: Vec<Pos2> = mids
            .iter()
            .zip(&rates)
            .map(|(&mx, &r)| pos2(mx, level(r)))
            .collect();
        let bottoms: Vec<Pos2> = mids.iter().map(|&mx| pos2(mx, area.bottom())).collect();
        Fill::Solid(theme::SHADES[2]).band(&painter, &tops, &bottoms);
        painter.add(Shape::line(tops, Stroke::new(1.5, theme::FG)));
    } else {
        empty(area, t("chart-empty"), theme::MUTE);
    }
    y = area.bottom() + GAP;

    // トークンの移り（1 分あたり）。
    let rates: Vec<i64> = obs.tally.usage.iter().map(tokens_per_minute).collect();
    let top = rates.iter().copied().max().unwrap_or(0);
    title(
        y,
        t("obs-tokens"),
        (top > 0).then(|| t_with("obs-rate-tokens", [("tokens", tokens(top).into())])),
    );
    let area = Rect::from_x_y_ranges(left..=right, y + TITLE..=y + TITLE + TOKENS);
    areas.push(area);
    if top > 0 {
        for (bin, rate) in obs.tally.usage.iter().zip(&rates) {
            #[allow(clippy::cast_precision_loss)]
            let h = area.height() * (*rate as f32 / top as f32);
            let (l, r) = (x(bin.from), x(bin.to));
            let inset = if r - l > 3.0 { 0.5 } else { 0.0 };
            let bar = Rect::from_min_max(
                pos2(l + inset, area.bottom() - h),
                pos2(r - inset, area.bottom()),
            );
            painter.rect_filled(bar, 0.0, theme::SHADES[1]);
        }
    } else {
        empty(area, t("chart-empty"), theme::MUTE);
    }
    y = area.bottom() + GAP;

    // load（1 分）。
    let area = Rect::from_x_y_ranges(left..=right, y + TITLE..=y + TITLE + LOAD);
    areas.push(area);
    match &obs.load {
        Section::Ready(load) if !load.points.is_empty() => {
            let top = load.points.iter().map(|(_, v)| *v).fold(1.0_f64, f64::max);
            title(
                y,
                t("obs-load"),
                Some(t_with(
                    "obs-load-top",
                    [("load", format!("{top:.1}").into())],
                )),
            );
            #[allow(clippy::cast_possible_truncation)]
            let level = |v: f64| area.bottom() - area.height() * (v / top) as f32;
            // 点の間の 2 倍より離れた所（値の欠け）では、線を切る。
            for run in load.points.chunk_by(|a, b| b.0 - a.0 <= 2 * obs.step) {
                let line: Vec<Pos2> = run.iter().map(|(at, v)| pos2(x(*at), level(*v))).collect();
                painter.add(Shape::line(line, Stroke::new(1.5, theme::FG)));
            }
        }
        Section::Ready(_) => {
            title(y, t("obs-load"), None);
            empty(area, t("obs-load-empty"), theme::MUTE);
        }
        Section::Failed(why) => {
            title(y, t("obs-load"), None);
            let why = t_with("obs-load-failed", [("why", text(why).into())]);
            empty(area, why, theme::BAD);
        }
    }
    painter.text(
        pos2(left + 120.0, y + 4.0),
        Align2::LEFT_TOP,
        t("obs-load-source"),
        small.clone(),
        theme::MUTE,
    );
    y = area.bottom() + GAP;

    // セッションの帯。
    let more = obs.tally.sessions.len() - bands.len();
    title(
        y,
        t("obs-sessions"),
        (more > 0).then(|| t_with("obs-more", [("n", more.to_string().into())])),
    );
    let area = Rect::from_x_y_ranges(left..=right, y + TITLE..=y + TITLE + rows * ROW);
    areas.push(area);
    if bands.is_empty() {
        empty(area, t("chart-empty"), theme::MUTE);
    }
    for (i, band) in bands.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let top = area.top() + i as f32 * ROW + 2.0;
        let (l, r) = (x(band.from), x(band.to).max(x(band.from) + 3.0));
        let bar = Rect::from_min_max(pos2(l, top), pos2(r, top + ROW - 5.0));
        let color = Role::named(band.role.as_deref()).color();
        painter.rect_filled(bar, 3.0, color.gamma_multiply(0.85));
        let name = band.name.clone().unwrap_or_else(|| band.id.clone());
        let galley = painter.layout_no_wrap(name, small.clone(), theme::BG);
        // 帯に入れば帯の中に暗い字で、入らなければ帯の後ろ（右に余りが無ければ前）に明るい字で。
        if galley.size().x + 8.0 <= bar.width() {
            painter.galley(
                pos2(l + 4.0, bar.center().y - galley.size().y / 2.0),
                galley,
                theme::BG,
            );
        } else {
            let name = band.name.clone().unwrap_or_else(|| band.id.clone());
            let galley = painter.layout_no_wrap(name, small.clone(), theme::FG);
            let after = r + 4.0;
            let at = if after + galley.size().x <= right {
                after
            } else {
                l - 4.0 - galley.size().x
            };
            painter.galley(
                pos2(at, bar.center().y - galley.size().y / 2.0),
                galley,
                theme::FG,
            );
        }
    }
    y = area.bottom();

    // 時刻の目盛りと、どの段にも引く縦の細い線。
    for tick in ticks(from, to) {
        let tx = x(tick);
        for area in &areas {
            painter.line_segment(
                [pos2(tx, area.top()), pos2(tx, area.bottom())],
                Stroke::new(1.0, theme::LINE.gamma_multiply(0.6)),
            );
        }
        let label = clock::short(ms(tick));
        let label = if to - from > 2 * 86_400 {
            label.get(..5).unwrap_or_default().to_owned()
        } else {
            label.get(6..).unwrap_or_default().to_owned()
        };
        painter.text(
            pos2(tx, y + 6.0),
            Align2::CENTER_TOP,
            label,
            small.clone(),
            theme::MUTE,
        );
    }

    // 重ねると、どの段にも同じ時刻の縦の線。
    let hover = response.hover_pos()?;
    #[allow(clippy::cast_possible_truncation)]
    let at =
        from + (((hover.x - left) / (right - left)).clamp(0.0, 1.0) * (to - from) as f32) as i64;
    let line_x = x(at);
    for area in &areas {
        painter.extend(Shape::dashed_line(
            &[pos2(line_x, area.top()), pos2(line_x, area.bottom())],
            Stroke::new(1.0, theme::MUTE),
            4.0,
            3.0,
        ));
    }
    Some(at)
}

/// 目盛りの時刻（日本の時刻の境に揃え、8 つまで）。
fn ticks(from: i64, to: i64) -> Vec<i64> {
    const SHIFT: i64 = 9 * 3_600;
    let every = [
        3_600,
        3 * 3_600,
        6 * 3_600,
        12 * 3_600,
        86_400,
        2 * 86_400,
        7 * 86_400,
    ]
    .into_iter()
    .find(|every| (to - from) / every <= 8)
    .unwrap_or(7 * 86_400);
    let mut at = (from + SHIFT).div_euclid(every) * every - SHIFT;
    if at < from {
        at += every;
    }
    let mut out = Vec::new();
    while at < to {
        out.push(at);
        at += every;
    }
    out
}

/// 右の板: 指した時刻の値と、その時刻の束ねに行の在ったセッション（束ねの中のコストの順）。
fn side(ui: &mut Ui, obs: &Observatory, pointed: Option<i64>) {
    // 重ねていなければ、行の在るいちばん後の束ねの真ん中（無ければ castlist が読み始めた時刻）。
    let latest = obs
        .tally
        .usage
        .iter()
        .rev()
        .find(|bin| bin.requests > 0)
        .map(|bin| bin.from + (bin.to - bin.from) / 2);
    let at = pointed
        .or(latest)
        .unwrap_or_else(|| obs.as_of.clamp(obs.window.from, obs.window.to - 1));
    heading(
        ui,
        t_with("obs-at", [("time", clock::short(ms(at)).into())]),
    );
    let bin = bin_at(&obs.tally.usage, at);
    let load = match &obs.load {
        Section::Ready(load) => load_at(load, at, obs.step).map(|v| format!("{v:.2}")),
        Section::Failed(_) => None,
    };
    let dash = || "—".to_owned();
    for (name, value) in [
        (
            t("obs-cost"),
            bin.map(|b| {
                t_with(
                    "obs-rate-cost",
                    [("cost", dollars(cost_per_hour(b)).into())],
                )
            }),
        ),
        (
            t("obs-tokens"),
            bin.map(|b| {
                t_with(
                    "obs-rate-tokens",
                    [("tokens", tokens(tokens_per_minute(b)).into())],
                )
            }),
        ),
        (t("obs-load"), load),
    ] {
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).color(theme::MUTE));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(value.unwrap_or_else(dash)).size(18.0));
            });
        });
    }
    ui.separator();
    heading(ui, t("obs-overlap"));
    // その束ねに行の在ったセッション（束ねの中のコストの高い順。答えの束ねのまま）と、束ねの中のコスト。名・役割・課題は帯から引く。
    let overlap: &[BinSession] = bin.map_or(&[], |bin| &bin.sessions);
    if overlap.is_empty() {
        note(ui, t("obs-overlap-none"));
    }
    for one in overlap.iter().take(10) {
        let band = obs.tally.sessions.iter().find(|band| band.id == one.id);
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
            let role = band.and_then(|band| band.role.as_deref());
            ui.painter()
                .circle_filled(dot.center(), 4.0, Role::named(role).color());
            let name = band
                .and_then(|band| band.name.clone())
                .unwrap_or_else(|| one.id.clone());
            ui.label(name);
            if let Some(subject) = band.and_then(|band| band.subject.as_ref()) {
                ui.label(RichText::new(subject).small().color(theme::MUTE));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(dollars(one.cost));
            });
        });
    }
    if overlap.len() > 10 {
        note(
            ui,
            t_with(
                "more-rows",
                [("n", (overlap.len() - 10).to_string().into())],
            ),
        );
    }
    ui.separator();
    note(ui, t("obs-hint"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 目盛りは日本の時刻の境で_8_つまで() {
        // 2026-12-26 01:00 UTC（日本の 10:00）からの 24 時間。
        let from = 1_798_246_800;
        let ticks = ticks(from, from + 86_400);
        assert_eq!(ticks.len(), 8);
        assert!(ticks.iter().all(|t| (t + 9 * 3_600) % (3 * 3_600) == 0));
        assert!(ticks[0] >= from);
    }

    #[test]
    fn 率は束ねの長さで割る() {
        let bin = Bin {
            from: 0,
            to: 600,
            cost: 1_000_000,
            tokens: 6_000,
            requests: 1,
            sessions: Vec::new(),
        };
        assert_eq!(cost_per_hour(&bin), 6_000_000);
        assert_eq!(tokens_per_minute(&bin), 600);
        let load = Load {
            points: vec![(0, 1.0), (60, 2.0)],
        };
        assert_eq!(load_at(&load, 50, 60), Some(2.0));
        assert_eq!(load_at(&load, 200, 60), None);
    }
}
