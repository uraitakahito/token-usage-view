//! 夜の計器盤: 上に期間と班の札、札 4 枚（額・トークン・cache 読みの割合・セッションとリクエスト。前の期間との差）、
//! model ごとに重ねた額の移りと役割ごとの棒、セッションごとの表（トークンの内訳の帯。押すと額の内訳）、課題ごとと長い入力の割増。
//! セッションの画面（`/?session=<id>`）は、頭にセッションの名とラベルを出し、ほかは同じ形でそのセッションだけを出す。
use egui::{Align, Button, Label, Layout, RichText, Sense, Ui, vec2};
use token_usage_view_core::clock;
use token_usage_view_core::number::{count, dollars, percent, tokens};
use token_usage_view_core::period::{DAY, Period};
use token_usage_view_core::query::{self, Pairs};
use token_usage_view_core::section::Section;
use token_usage_view_core::usage::context::Context;
use token_usage_view_core::usage::long::{Long, Terms};
use token_usage_view_core::usage::summary::{Group, Line, Total};
use token_usage_view_core::usage::{Costs, Cut, SessionHead, Tokens, Usage};

use crate::chart;
use crate::i18n::{t, t_with, text};
use crate::parts::{Fill, boxed, card, chip, heading, note, stack};
use crate::shapes::Role;
use crate::theme;

/// 表に出すセッションと課題の数（ほかは数だけ）。
const SESSIONS_SHOWN: usize = 15;
const SUBJECTS_SHOWN: usize = 10;

/// 画面の頼み（`App` が行う）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// URL の引数を 1 つ替える（`None` は外す）。期間を替えると、直に決めた期間（`from`・`to`）も外す。
    Set(&'static str, Option<String>),
    /// 引数 `Pairs` の画面へ移る。
    Go(Pairs),
    /// セッションの額の内訳を開く・閉じる。
    Toggle(String),
}

/// 期間の名。
fn period_name(period: Period) -> String {
    match period {
        Period::Day => t("period-24h"),
        Period::Week => t("period-7d"),
        Period::Month => t("period-30d"),
    }
}

/// 上の行: 期間と班の札（セッションの画面は、戻る札と期間の札）。班の候補 `projects` は、いちばん後に読めた答えの物。
pub fn filters(
    ui: &mut Ui,
    query: &Pairs,
    usage: Option<&Usage>,
    projects: &[String],
    asks: &mut Vec<Ask>,
) {
    let session = query::one(query, "session").is_some();
    let custom = query::one(query, "from").is_some() || query::one(query, "to").is_some();
    let chosen = query::one(query, "period").and_then(Period::parse);
    let shown = match (chosen, custom, session) {
        (Some(period), _, _) => Some(period),
        (None, true, _) => None,
        (None, false, true) => Some(Period::Month),
        (None, false, false) => Some(Period::Day),
    };
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if session && ui.add(Button::new(t("back"))).clicked() {
            asks.push(Ask::Go(Pairs::new()));
        }
        ui.label(RichText::new(t("filter-period")).color(theme::MUTE));
        for period in Period::ALL {
            if chip(ui, period_name(period), shown == Some(period)) {
                asks.push(Ask::Set("period", Some(period.as_str().to_owned())));
            }
        }
        if let Some(usage) = usage.filter(|u| u.period.is_none()) {
            let span = t_with(
                "period-custom",
                [
                    ("from", clock::short(usage.window.from).into()),
                    ("to", clock::short(usage.window.to).into()),
                ],
            );
            ui.label(RichText::new(span).color(theme::FG));
        }
        if session {
            return;
        }
        ui.add_space(12.0);
        ui.label(RichText::new(t("filter-project")).color(theme::MUTE));
        let current = query::one(query, "project");
        if chip(ui, t("project-all"), current.is_none()) {
            asks.push(Ask::Set("project", None));
        }
        let mut names: Vec<&str> = projects.iter().map(String::as_str).collect();
        // 候補に無い今の班も出す（期間を替えても、選んだ班が消えないように）。
        if let Some(current) = current.filter(|c| !names.contains(c)) {
            names.push(current);
        }
        for name in names {
            if chip(ui, name.to_owned(), current == Some(name)) {
                asks.push(Ask::Set("project", Some(name.to_owned())));
            }
        }
    });
    ui.add_space(6.0);
}

/// 計器盤の全部。
pub fn show(ui: &mut Ui, usage: &Usage, opened: Option<&str>, asks: &mut Vec<Ask>) {
    notes(ui, usage);
    if let Some(head) = &usage.session {
        session_head(ui, head);
        ui.add_space(8.0);
    }
    // 幅は、札を置く前に量る（中身が札をはみ出しても、ほかの節の幅を変えない）。
    let width = ui.available_width();
    cards(ui, usage, width);
    ui.add_space(12.0);
    if let Some(context) = &usage.context {
        column(ui, width, |ui| grown(ui, context, usage.session.as_ref()));
        ui.add_space(12.0);
    }
    let gap = ui.spacing().item_spacing.x;
    let left = (width * 0.64).floor();
    ui.horizontal_top(|ui| {
        column(ui, left, |ui| costs(ui, usage));
        column(ui, width - left - gap, |ui| roles(ui, &usage.tally.roles));
    });
    ui.add_space(12.0);
    column(ui, width, |ui| {
        sessions(ui, &usage.tally.sessions, opened, asks)
    });
    ui.add_space(12.0);
    let half = ((width - gap) / 2.0).floor();
    ui.horizontal_top(|ui| {
        column(ui, half, |ui| subjects(ui, &usage.tally.subjects));
        column(ui, width - half - gap, |ui| long(ui, &usage.tally.long));
    });
    ui.add_space(16.0);
}

/// 幅 `width` の枠の節。
fn column(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
        boxed(ui, |ui| {
            // 枠の内の余白（左右 14 と線）を除いた幅。
            ui.set_width(width - 30.0);
            add(ui);
        });
    });
}

/// 読んだ時刻と、読み切れなかった訳。
fn notes(ui: &mut Ui, usage: &Usage) {
    ui.horizontal_wrapped(|ui| {
        note(
            ui,
            t_with("as-of", [("time", clock::local(usage.as_of).into())]),
        );
        let read = count(i64::try_from(usage.read).unwrap_or(i64::MAX));
        match usage.cut {
            Some(Cut::Rows) => {
                ui.label(
                    RichText::new(t_with("cut-rows", [("read", read.into())])).color(theme::BAD),
                );
            }
            Some(Cut::Time) => {
                ui.label(
                    RichText::new(t_with("cut-time", [("read", read.into())])).color(theme::BAD),
                );
            }
            None => {}
        }
        if let Some(Section::Ready(previous)) = &usage.previous
            && previous.cut.is_some()
        {
            ui.label(RichText::new(t("previous-cut")).color(theme::BAD));
        }
    });
}

/// セッションの画面の頭。
fn session_head(ui: &mut Ui, head: &Section<SessionHead>) {
    let width = ui.available_width();
    column(ui, width, |ui| match head {
        Section::Ready(head) => {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(t_with(
                        "session-title",
                        [("name", head.name.clone().into())],
                    ))
                    .size(20.0)
                    .strong(),
                );
                note(ui, head.id.clone());
            });
            ui.horizontal_wrapped(|ui| {
                let none = t("none");
                let setting = t_with(
                    "session-model",
                    [
                        (
                            "model",
                            head.model.clone().unwrap_or_else(|| none.clone()).into(),
                        ),
                        (
                            "effort",
                            head.effort.clone().unwrap_or_else(|| none.clone()).into(),
                        ),
                    ],
                );
                ui.label(setting);
                // 班・役割・課題（計器盤の表と同じ決まりで、server が読んだ物）。
                let or_none =
                    |value: &Option<String>| value.clone().unwrap_or_else(|| none.clone());
                ui.label(t_with(
                    "session-place",
                    [
                        ("project", or_none(&head.project).into()),
                        ("role", or_none(&head.role).into()),
                        ("subject", or_none(&head.subject).into()),
                    ],
                ));
                if let Some(cli) = &head.cli {
                    ui.label(
                        RichText::new(t_with("cli", [("cli", cli.clone().into())]))
                            .color(theme::MUTE),
                    );
                }
                for (key, value) in &head.labels {
                    note(ui, format!("{key}: {value}"));
                }
            });
        }
        Section::Failed(why) => {
            ui.label(
                RichText::new(t_with("session-unread", [("why", text(why).into())]))
                    .color(theme::BAD),
            );
        }
    });
}

/// 前の期間との差の字と色。前の期間が無い・読めなければ無い。
fn change(now: i64, before: i64) -> (String, egui::Color32) {
    if before <= 0 {
        return (t("change-none"), theme::MUTE);
    }
    #[allow(clippy::cast_precision_loss)]
    let rate = (now - before) as f64 / before as f64 * 100.0;
    // 丸めて 0 になる差は、符号を付けない（`-0 %` と出さない）。
    let rate = if rate.abs() < 0.5 { 0.0 } else { rate };
    let color = if rate > 0.0 {
        theme::BAD
    } else if rate < 0.0 {
        theme::GOOD
    } else {
        theme::MUTE
    };
    (
        t_with(
            "change",
            [(
                "change",
                if rate == 0.0 {
                    "±0 %".to_owned()
                } else {
                    format!("{rate:+.0} %")
                }
                .into(),
            )],
        ),
        color,
    )
}

/// 前の期間の全体（読めていれば）。
fn before(usage: &Usage) -> Option<&Total> {
    match &usage.previous {
        Some(Section::Ready(previous)) => Some(&previous.total),
        _ => None,
    }
}

/// 差の行。前の期間を読めなければ、その訳。
fn change_line(ui: &mut Ui, usage: &Usage, pick: impl Fn(&Total) -> i64) {
    match (&usage.previous, before(usage)) {
        (_, Some(previous)) => {
            let (text, color) = change(pick(&usage.tally.total), pick(previous));
            ui.label(RichText::new(text).small().color(color));
        }
        (Some(Section::Failed(why)), None) => {
            note(ui, t("change-unread")).on_hover_text(text(why));
        }
        _ => {}
    }
}

/// トークンの内訳の帯の段。
fn token_parts(tokens: &Tokens) -> [(i64, Fill); 4] {
    [
        (tokens.input, Fill::Solid(theme::INPUT)),
        (tokens.cache_read, Fill::Solid(theme::CACHE_READ)),
        (tokens.cache_write(), Fill::Solid(theme::CACHE_WRITE)),
        (tokens.output, Fill::Hatch(theme::INPUT)),
    ]
}

/// 札 4 枚。
fn cards(ui: &mut Ui, usage: &Usage, width: f32) {
    let total = &usage.tally.total;
    let gap = 12.0;
    let width = ((width - 3.0 * gap) / 4.0).floor();
    let size = vec2(width, 100.0);
    let period = usage.period.map_or_else(|| t("period-chosen"), period_name);
    let big = |ui: &mut Ui, text: String| {
        ui.label(RichText::new(text).size(30.0).strong());
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        card(ui, size, true, |ui| {
            ui.label(
                RichText::new(t_with("card-cost", [("period", period.into())])).color(theme::MUTE),
            );
            big(ui, dollars(total.cost));
            change_line(ui, usage, |x| x.cost);
        });
        card(ui, size, false, |ui| {
            ui.label(RichText::new(t("card-tokens")).color(theme::MUTE));
            big(ui, tokens(total.tokens.total()));
            stack(
                ui,
                ui.available_width(),
                6.0,
                total.tokens.total(),
                &token_parts(&total.tokens),
            );
            change_line(ui, usage, |x| x.tokens.total());
        });
        card(ui, size, false, |ui| {
            ui.label(RichText::new(t("card-cache")).color(theme::MUTE));
            let share = total.tokens.cache_read_share();
            big(ui, share.map_or_else(|| "–".to_owned(), percent));
            let read = tokens(total.tokens.cache_read);
            ui.horizontal(|ui| {
                note(ui, t_with("card-cache-tokens", [("tokens", read.into())]));
                if let (Some(now), Some(then)) = (
                    share,
                    before(usage).and_then(|b| b.tokens.cache_read_share()),
                ) {
                    let points = format!("{:+.1}", (now - then) * 100.0);
                    note(ui, t_with("change-points", [("change", points.into())]));
                }
            });
        });
        card(ui, size, false, |ui| {
            ui.label(RichText::new(t("card-sessions")).color(theme::MUTE));
            let sessions = i64::try_from(total.sessions).unwrap_or(i64::MAX);
            big(
                ui,
                format!("{} · {}", count(sessions), count(total.requests)),
            );
            ui.horizontal(|ui| {
                if total.requests > 0 {
                    let each = total.cost / total.requests;
                    note(
                        ui,
                        t_with("card-per-request", [("cost", per_request(each).into())]),
                    );
                }
                change_line(ui, usage, |x| x.requests);
            });
        });
    });
}

/// 1 リクエストの額（小さいので、小数 3 桁まで）。
fn per_request(micro: i64) -> String {
    let mills = (micro.max(0) + 500) / 1_000;
    format!("${}.{:03}", mills / 1_000, mills % 1_000)
}

/// 額の移りの節。
fn costs(ui: &mut Ui, usage: &Usage) {
    let step = if usage.step >= DAY {
        t("step-day")
    } else {
        t("step-hour")
    };
    ui.horizontal_wrapped(|ui| {
        heading(ui, t_with("chart-title", [("step", step.into())]));
        ui.add_space(12.0);
        for (i, model) in usage.tally.models.iter().enumerate() {
            chart::fill(i).swatch(ui);
            note(ui, chart::model_name(model));
        }
    });
    chart::costs(
        ui,
        usage.window,
        usage.step,
        &usage.tally.models,
        &usage.tally.spans,
        200.0,
    );
}

/// 文脈の伸び（セッションの画面だけ）。窓と要約の時刻は頭（`GetSession`）から読むので、頭を引けなければ描かない。
fn grown(ui: &mut Ui, context: &Context, head: Option<&Section<SessionHead>>) {
    heading(ui, t("context-title"));
    let Some(largest) = context.peaks.iter().map(|peak| peak.tokens).max() else {
        note(ui, t("context-empty"));
        return;
    };
    let head = match head {
        Some(Section::Ready(head)) => Some(head),
        _ => None,
    };
    let compactions = head.map_or(&[][..], |head| &head.compactions);
    let window = head.and_then(|head| head.window);
    ui.label(t_with(
        "context-largest",
        [
            ("tokens", tokens(largest).into()),
            (
                "count",
                count(i64::try_from(compactions.len()).unwrap_or(i64::MAX)).into(),
            ),
        ],
    ));
    chart::context(
        ui,
        &chart::Context {
            peaks: &context.peaks,
            compactions,
            window,
            line: context.line.as_ref(),
            hours: &context.hours,
        },
        180.0,
    );
    if window.is_some() {
        note(ui, t("context-keys"));
    } else {
        note(ui, t("context-keys-unwindowed"));
    }
}

/// 役割の名（無ければ「無し」）。
fn name_or_none(name: Option<&String>) -> String {
    name.cloned().unwrap_or_else(|| t("none"))
}

/// 名と、額の棒と、額の行。
fn bar_row(
    ui: &mut Ui,
    name: String,
    cost: i64,
    top: i64,
    color: egui::Color32,
    mark: Option<Role>,
) {
    let width = ui.available_width();
    ui.horizontal(|ui| {
        if let Some(role) = mark {
            let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            role.paint(ui.painter(), rect);
        }
        let name_width = (width * 0.45).max(80.0);
        ui.allocate_ui_with_layout(
            vec2(name_width, 20.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_width(name_width);
                ui.add(Label::new(name).truncate());
            },
        );
        let bar = (width - name_width - 120.0).max(20.0);
        let (rect, _) = ui.allocate_exact_size(vec2(bar, 10.0), Sense::hover());
        if top > 0 {
            #[allow(clippy::cast_precision_loss)]
            let w = (bar * (cost as f32 / top as f32)).max(2.0);
            let filled = egui::Rect::from_min_size(rect.min, vec2(w, rect.height()));
            ui.painter().rect_filled(filled, 2.0, color);
        }
        ui.label(dollars(cost));
    });
}

/// 役割ごとの棒。
fn roles(ui: &mut Ui, roles: &[Group]) {
    heading(ui, t("roles-title"));
    ui.add_space(6.0);
    let top = roles.iter().map(|g| g.cost).max().unwrap_or(0);
    for group in roles {
        let role = Role::named(group.name.as_deref());
        bar_row(
            ui,
            name_or_none(group.name.as_ref()),
            group.cost,
            top,
            role.color(),
            Some(role),
        );
    }
    if roles.is_empty() {
        note(ui, t("chart-empty"));
    }
}

/// 課題ごとの棒。
fn subjects(ui: &mut Ui, subjects: &[Group]) {
    heading(ui, t("subjects-title"));
    ui.add_space(6.0);
    let top = subjects.iter().map(|g| g.cost).max().unwrap_or(0);
    for group in subjects.iter().take(SUBJECTS_SHOWN) {
        let name = name_or_none(group.name.as_ref());
        bar_row(ui, name, group.cost, top, theme::SHADES[0], None);
    }
    more(ui, subjects.len(), SUBJECTS_SHOWN);
    if subjects.is_empty() {
        note(ui, t("chart-empty"));
    }
}

/// 出さなかった数の注。
fn more(ui: &mut Ui, all: usize, shown: usize) {
    if all > shown {
        note(ui, t_with("more-rows", [("n", (all - shown).into())]));
    }
}

/// 表の升（幅 `width`）。
fn cell(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        vec2(width, 22.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_width(width);
            add(ui);
        },
    );
}

/// セッションごとの表。
fn sessions(ui: &mut Ui, lines: &[Line], opened: Option<&str>, asks: &mut Vec<Ask>) {
    heading(ui, t("sessions-title"));
    ui.add_space(6.0);
    let width = ui.available_width();
    let columns = [0.22, 0.12, 0.2, 0.36, 0.1].map(|f: f32| (width * f).floor() - 8.0);
    ui.horizontal(|ui| {
        for (i, key) in [
            t("col-session"),
            t("col-subject"),
            t("col-model"),
            t("col-tokens"),
            t("col-cost"),
        ]
        .into_iter()
        .enumerate()
        {
            cell(ui, columns[i], |ui| {
                note(ui, key);
            });
        }
    });
    ui.separator();
    let top = lines
        .iter()
        .take(SESSIONS_SHOWN)
        .map(|line| line.tokens.total())
        .max()
        .unwrap_or(0);
    for line in lines.iter().take(SESSIONS_SHOWN) {
        let open = opened == Some(line.id.as_str());
        ui.horizontal(|ui| {
            cell(ui, columns[0], |ui| {
                let name = line.name.clone().unwrap_or_else(|| line.id.clone());
                let button = Button::selectable(open, name).truncate();
                if ui.add(button).clicked() {
                    asks.push(Ask::Toggle(line.id.clone()));
                }
            });
            cell(ui, columns[1], |ui| {
                ui.add(Label::new(name_or_none(line.subject.as_ref())).truncate());
            });
            cell(ui, columns[2], |ui| {
                let model = line.model.clone().unwrap_or_else(|| t("none"));
                let setting = match &line.effort {
                    Some(effort) => format!("{model} · {effort}"),
                    None => model,
                };
                ui.add(Label::new(setting).truncate());
            });
            cell(ui, columns[3], |ui| {
                let bar = stack(ui, columns[3] - 8.0, 10.0, top, &token_parts(&line.tokens));
                let tokens_text = format!(
                    "{} {} / {} {} / {} {} / {} {}",
                    t("token-input"),
                    tokens(line.tokens.input),
                    t("token-cache-read"),
                    tokens(line.tokens.cache_read),
                    t("token-cache-write"),
                    tokens(line.tokens.cache_write()),
                    t("token-output"),
                    tokens(line.tokens.output)
                );
                bar.on_hover_text(tokens_text);
            });
            cell(ui, columns[4], |ui| {
                ui.label(dollars(line.costs.cost));
            });
        });
        if open {
            breakdown(ui, line, asks);
        }
    }
    more(ui, lines.len(), SESSIONS_SHOWN);
    if lines.is_empty() {
        note(ui, t("chart-empty"));
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        for (key, fill) in [
            (t("token-input"), Fill::Solid(theme::INPUT)),
            (t("token-cache-read"), Fill::Solid(theme::CACHE_READ)),
            (t("token-cache-write"), Fill::Solid(theme::CACHE_WRITE)),
            (t("token-output"), Fill::Hatch(theme::INPUT)),
        ] {
            fill.swatch(ui);
            note(ui, key);
        }
    });
}

/// セッション 1 つの額の内訳（開いた時）。
fn breakdown(ui: &mut Ui, line: &Line, asks: &mut Vec<Ask>) {
    let Costs {
        cost,
        parts,
        unsplit,
    } = line.costs;
    ui.indent(("breakdown", &line.id), |ui| {
        ui.horizontal_wrapped(|ui| {
            for (key, micro) in [
                (t("token-input"), parts.input),
                (t("token-output"), parts.output),
                (t("token-cache-read"), parts.cache_read),
                (t("part-cache-write-5m"), parts.cache_write_5m),
                (t("part-cache-write-1h"), parts.cache_write_1h),
            ] {
                ui.label(RichText::new(format!("{key} {}", dollars(micro))).small());
            }
            if unsplit > 0 {
                ui.label(
                    RichText::new(t_with("part-unsplit", [("cost", dollars(unsplit).into())]))
                        .small()
                        .color(theme::MUTE),
                );
            }
            note(
                ui,
                t_with(
                    "session-requests",
                    [
                        ("requests", line.requests.into()),
                        ("cost", dollars(cost).into()),
                    ],
                ),
            );
            if ui.link(t("session-open")).clicked() {
                asks.push(Ask::Go(vec![("session".to_owned(), line.id.clone())]));
            }
        });
    });
}

/// 長い入力の割増の節。
fn long(ui: &mut Ui, long: &Long) {
    heading(ui, t("long-title"));
    ui.add_space(6.0);
    if long.models.is_empty() {
        note(ui, t("long-empty"));
    }
    for model in &long.models {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&model.model).strong());
            note(
                ui,
                t_with(
                    "long-threshold",
                    [("tokens", count(model.threshold).into())],
                ),
            );
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(t_with(
                "long-over",
                [
                    ("over", model.over.into()),
                    ("requests", model.requests.into()),
                ],
            ));
            let extra = match (model.extra, model.extra_partial) {
                (None, _) => t("long-extra-unknown"),
                (Some(extra), true) => {
                    t_with("long-extra-partial", [("extra", dollars(extra).into())])
                }
                (Some(extra), false) => t_with("long-extra", [("extra", dollars(extra).into())]),
            };
            ui.label(extra);
        });
        if model.straddle > 0 {
            note(ui, t_with("long-straddle", [("n", model.straddle.into())]));
        }
        if let Some(left) = model.near() {
            note(ui, t_with("long-near", [("tokens", count(left).into())]));
        }
        match model.terms {
            Some(Terms::Haiku) => {
                note(ui, t("long-terms-haiku"));
            }
            Some(Terms::Astra) => {
                note(ui, t("long-terms-astra"));
            }
            None => {}
        }
        ui.add_space(4.0);
    }
    if !long.unknown.is_empty() {
        note(
            ui,
            t_with("long-unknown", [("models", long.unknown.join(", ").into())]),
        );
    }
    if long.banded {
        note(ui, t("long-banded"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn リクエスト_1_つの額は小数_3_桁() {
        assert_eq!(per_request(65_000), "$0.065");
        assert_eq!(per_request(1_234_567), "$1.235");
        assert_eq!(per_request(-1), "$0.000");
    }
}
