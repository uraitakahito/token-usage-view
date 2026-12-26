//! 画面の全部の状態と、描く所。
//!
//! HTTP・URL・ブラウザには触れない（ブラウザの入口 `web.rs` か、試験が、言葉を渡して描かせる）。
use egui::{Button, CentralPanel, Panel, RichText, Ui};
use token_usage_view_core::{NAME, VERSION};

use crate::i18n::{self, Lang, t, t_with};
use crate::theme;

/// 画面の今の状態（ブラウザでは `document.body` の `data-` の欄に書く。ブラウザの試験が読む）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// `ready`（描けた）。
    pub state: &'static str,
    /// 今の言葉（`ja`・`en`）。
    pub lang: &'static str,
}

/// 画面の全部。
pub struct App {
    lang: Lang,
}

impl App {
    /// 言語 `lang` で画面を開く。
    pub fn new(lang: Lang) -> Self {
        Self { lang }
    }

    /// 今の言葉。
    pub fn lang(&self) -> Lang {
        self.lang
    }

    /// 画面の今の状態。
    pub fn status(&self) -> Status {
        Status {
            state: "ready",
            lang: self.lang.id(),
        }
    }

    /// 描く: 上の帯に製品の名と版と 3 つの見方の名、その下に作りかけの字。
    /// 見方のうち、今あるのは夜の計器盤（`/`）だけ。紙面と観測台は、足すまで「準備中」で押せない。
    pub fn ui(&mut self, ui: &mut Ui) {
        i18n::set(self.lang);
        Panel::top("bar").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(NAME).size(17.0));
                let version = t_with("version", [("version", VERSION.into())]);
                ui.label(RichText::new(version).small().color(theme::MUTE));
                ui.separator();
                // 今の見方（押しても移らない）。
                ui.add(Button::selectable(true, t("view-dashboard")));
                for view in [t("view-paper"), t("view-observatory")] {
                    let soon = t_with("view-soon", [("view", view.into())]);
                    ui.add_enabled(false, Button::new(soon));
                }
            });
        });
        CentralPanel::default().show(ui, |ui| {
            ui.label(RichText::new(t("skeleton")).color(theme::MUTE));
        });
    }
}
