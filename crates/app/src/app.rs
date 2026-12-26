//! 画面の全部の状態と、描く所。
//!
//! HTTP・URL・ブラウザには触れない。頼みたいことは [`Effect`] で出し、外（ブラウザの入口 `web.rs` か、試験）が行う。
//! 画面の URL の引数（`period`・`from`・`to`・`project`・`session`）は、そのまま `GET /api/usage` に渡す（確かめるのは server）。
use egui::{Button, CentralPanel, Panel, RichText, ScrollArea, Ui};
use token_usage_view_core::query::{self, Pairs};
use token_usage_view_core::usage::{API, PAPER, PATH, Usage};
use token_usage_view_core::{NAME, VERSION};

use crate::dashboard::{self, Ask};
use crate::i18n::{self, Lang, t, t_with};
use crate::parts::remote;
use crate::remote::{Failure, Fetch, Remote};
use crate::theme;

/// URL の引数の名（並べ直す時の順）。
const NAMES: [&str; 5] = ["session", "period", "from", "to", "project"];

/// 画面の外に頼むこと。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// server から読む。答えは [`App::answered`] に渡す。
    Fetch(Fetch),
    /// 今の URL をこの path に替え、履歴に 1 つ積む。
    Push(String),
    /// ほかの見方（server が返す頁）へ移る（ブラウザが開き直す）。
    Open(String),
}

/// 画面の今の状態（ブラウザでは `document.body` の `data-` の欄に書く。ブラウザの試験が読む）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// `ready`（描けた）。
    pub state: &'static str,
    /// 今の言葉（`ja`・`en`）。
    pub lang: &'static str,
    /// 見方（`dashboard`・`session`）。
    pub view: &'static str,
    /// `/api/usage` の読み（`loading`・`ready`・`failed`）。
    pub usage: &'static str,
}

/// 画面の全部。
pub struct App {
    lang: Lang,
    /// 今の URL の引数。
    query: Pairs,
    usage: Remote<Usage>,
    /// 額の内訳を開いたセッションの id。
    opened: Option<String>,
    /// いちばん後に読めた班の候補（読み直している間も、班の札を消さない）。
    projects: Vec<String>,
    effects: Vec<Effect>,
    /// 次の読みの頼みの番号。
    next_id: u64,
}

impl App {
    /// 言語 `lang` で、URL の引数 `search`（`?…`）の画面を開く。
    pub fn new(lang: Lang, search: &str) -> Self {
        let mut app = Self {
            lang,
            query: Pairs::new(),
            usage: Remote::default(),
            opened: None,
            projects: Vec::new(),
            effects: Vec::new(),
            next_id: 0,
        };
        app.moved(search);
        app
    }

    /// 今の言葉。
    pub fn lang(&self) -> Lang {
        self.lang
    }

    /// 頼みたいことを取り出す。
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    /// 読みの答えを受ける。
    pub fn answered(&mut self, id: u64, answer: Result<Vec<u8>, Failure>) {
        if self.usage.answered(id, &answer)
            && let Some(usage) = self.usage.data()
        {
            self.projects = usage
                .tally
                .projects
                .iter()
                .map(|p| p.name.clone())
                .collect();
        }
    }

    /// URL の引数が替わった（開いた・移った・ブラウザの戻ると進む）。
    pub fn moved(&mut self, search: &str) {
        self.query = query::parse(search);
        self.reload();
    }

    /// 読み直す。
    pub fn reload(&mut self) {
        let id = self.next_id;
        self.next_id += 1;
        let fetch = self.usage.fetch(id, &query::url(API, &self.query));
        self.effects.push(Effect::Fetch(fetch));
    }

    /// セッションの画面か。
    fn session(&self) -> Option<&str> {
        query::one(&self.query, "session")
    }

    /// 画面の今の状態。
    pub fn status(&self) -> Status {
        Status {
            state: "ready",
            lang: self.lang.id(),
            view: if self.session().is_some() {
                "session"
            } else {
                "dashboard"
            },
            usage: self.usage.state(),
        }
    }

    /// 描く: 上の帯に製品の名と版と 3 つの見方の名、その下に夜の計器盤（セッションの画面なら、そのセッションだけの計器盤）。
    /// 紙面（`/paper`）を押すと、今の URL の引数のまま紙面へ移る。観測台は、足すまで「準備中」で押せない。
    pub fn ui(&mut self, ui: &mut Ui) {
        i18n::set(self.lang);
        let mut asks = Vec::new();
        Panel::top("bar").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(NAME).size(17.0));
                let version = t_with("version", [("version", VERSION.into())]);
                ui.label(RichText::new(version).small().color(theme::MUTE));
                ui.separator();
                // 今の見方。セッションの画面からは、押すと計器盤へ戻る。
                let here = ui.add(Button::selectable(true, t("view-dashboard")));
                if here.clicked() && self.session().is_some() {
                    asks.push(Ask::Go(Pairs::new()));
                }
                if ui.add(Button::selectable(false, t("view-paper"))).clicked() {
                    let url = query::url(PAPER, &self.query);
                    self.effects.push(Effect::Open(url));
                }
                let soon = t_with("view-soon", [("view", t("view-observatory").into())]);
                ui.add_enabled(false, Button::new(soon));
            });
        });
        let mut reload = false;
        CentralPanel::default().show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                dashboard::filters(
                    ui,
                    &self.query,
                    self.usage.data(),
                    &self.projects,
                    &mut asks,
                );
                reload = remote(ui, &self.usage, |ui, usage| {
                    dashboard::show(ui, usage, self.opened.as_deref(), &mut asks);
                });
            });
        });
        if reload {
            self.reload();
        }
        for ask in asks {
            self.ask(ask);
        }
    }

    fn ask(&mut self, ask: Ask) {
        match ask {
            Ask::Set(name, value) => {
                let mut pairs: Pairs = self
                    .query
                    .iter()
                    .filter(|(n, _)| n != name && !(name == "period" && (n == "from" || n == "to")))
                    .cloned()
                    .collect();
                if let Some(value) = value {
                    pairs.push((name.to_owned(), value));
                }
                self.go(pairs);
            }
            Ask::Go(pairs) => self.go(pairs),
            Ask::Toggle(id) => {
                self.opened = if self.opened.as_deref() == Some(id.as_str()) {
                    None
                } else {
                    Some(id)
                };
            }
        }
    }

    /// 引数 `pairs` の画面へ移る（同じなら読み直すだけ）。
    fn go(&mut self, mut pairs: Pairs) {
        // 引数は、いつも同じ順に並べ直す。
        pairs.sort_by_key(|(name, _)| NAMES.iter().position(|n| n == name));
        if pairs == self.query {
            self.reload();
            return;
        }
        let url = query::url(PATH, &pairs);
        self.query = pairs;
        self.opened = None;
        self.reload();
        self.effects.insert(0, Effect::Push(url));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 期間を替えると_直に決めた期間を外し_引数を同じ順に並べる() {
        let mut app = App::new(
            Lang::Ja,
            "?project=ai&from=2026-12-01T00:00:00Z&to=2026-12-02T00:00:00Z",
        );
        app.take_effects();
        app.ask(Ask::Set("period", Some("7d".into())));
        let effects = app.take_effects();
        assert_eq!(effects[0], Effect::Push("/?period=7d&project=ai".into()));
        assert!(
            matches!(&effects[1], Effect::Fetch(f) if f.url == "/api/usage?period=7d&project=ai")
        );
        // 同じ所へは、履歴に積まずに読み直す。
        app.ask(Ask::Set("period", Some("7d".into())));
        let effects = app.take_effects();
        assert!(matches!(effects.as_slice(), [Effect::Fetch(_)]));
        app.ask(Ask::Set("project", None));
        assert_eq!(app.take_effects()[0], Effect::Push("/?period=7d".into()));
    }
}
