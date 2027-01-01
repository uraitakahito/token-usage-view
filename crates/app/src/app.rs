//! 画面の全部の状態と、描く所。
//!
//! HTTP・URL・ブラウザには触れない。頼みたいことは [`Effect`] で出し、外（ブラウザの入口 `web.rs` か、試験）が行う。
//! 見方は URL の path で決める（`/` は「概要」、`/observatory` は「負荷との比較」。同じ画面の 2 枚）。画面の URL の引数（`period`・`from`・
//! `to`・`project`・`session`）は、そのまま「概要」は `GET /api/usage` に、「負荷との比較」は `GET /api/observatory` に渡す（確かめるのは
//! server）。2 つの見方の間は、引数のまま（「負荷との比較」へは `session` を外して）履歴に積んで移る。
use egui::{Button, CentralPanel, Panel, RichText, ScrollArea, Ui};
use token_usage_view_core::observatory::{self as obs, Observatory};
use token_usage_view_core::period::Window;
use token_usage_view_core::query::{self, Pairs};
use token_usage_view_core::section::Section;
use token_usage_view_core::usage::{API, PAPER, PATH, Usage};
use token_usage_view_core::{NAME, VERSION};

use crate::dashboard::{self, Ask};
use crate::i18n::{self, Lang, t, t_with};
use crate::observatory;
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
    /// 見方（`dashboard`・`session`・`observatory`）。
    pub view: &'static str,
    /// 見方が読む物（「概要」は `/api/usage`、「負荷との比較」は `/api/observatory`）の読み（`loading`・`ready`・`failed`）。
    pub usage: &'static str,
    /// 「負荷との比較」の load の節（`ready`・`failed`。「負荷との比較」でない・まだ読めていなければ空）。
    pub load: &'static str,
}

/// 見方（画面の 2 枚。レポートは server が返す別の頁）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Dashboard,
    Observatory,
}

impl View {
    /// URL の path から（知らない path は「概要」）。
    fn of(path: &str) -> Self {
        if path == obs::PATH {
            Self::Observatory
        } else {
            Self::Dashboard
        }
    }

    fn path(self) -> &'static str {
        match self {
            Self::Dashboard => PATH,
            Self::Observatory => obs::PATH,
        }
    }
}

/// 「負荷との比較」へ渡す引数（「負荷との比較」は `session` を受けないので外す）。
fn without_session(pairs: &Pairs) -> Pairs {
    pairs
        .iter()
        .filter(|(n, _)| n != "session")
        .cloned()
        .collect()
}

/// 画面の全部。
pub struct App {
    lang: Lang,
    view: View,
    /// 今の URL の引数。
    query: Pairs,
    usage: Remote<Usage>,
    observatory: Remote<Observatory>,
    /// コストの内訳を開いたセッションの id。
    opened: Option<String>,
    /// いちばん後に読めたプロジェクトの候補（読み直している間も、プロジェクトの札を消さない）。
    projects: Vec<String>,
    effects: Vec<Effect>,
    /// 次の読みの頼みの番号。
    next_id: u64,
}

impl App {
    /// 言語 `lang` で、URL の path と引数 `location`（`/observatory?…`。path を略して `?…` だけなら `/`）の画面を開く。
    pub fn new(lang: Lang, location: &str) -> Self {
        let mut app = Self {
            lang,
            view: View::Dashboard,
            query: Pairs::new(),
            usage: Remote::default(),
            observatory: Remote::default(),
            opened: None,
            projects: Vec::new(),
            effects: Vec::new(),
            next_id: 0,
        };
        app.moved(location);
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
        let projects = if self.usage.answered(id, &answer) {
            self.usage.data().map(|u| &u.tally.projects)
        } else if self.observatory.answered(id, &answer) {
            self.observatory.data().map(|o| &o.tally.projects)
        } else {
            None
        };
        if let Some(projects) = projects {
            self.projects = projects.iter().map(|p| p.name.clone()).collect();
        }
    }

    /// URL の path と引数（`location`）が替わった（開いた・移った・ブラウザの戻ると進む）。
    pub fn moved(&mut self, location: &str) {
        let (path, search) = match location.find('?') {
            Some(at) => location.split_at(at),
            None => (location, ""),
        };
        self.view = View::of(if path.is_empty() { PATH } else { path });
        self.query = query::parse(search);
        self.reload();
    }

    /// 読み直す。
    pub fn reload(&mut self) {
        let id = self.next_id;
        self.next_id += 1;
        let fetch = match self.view {
            View::Dashboard => self.usage.fetch(id, &query::url(API, &self.query)),
            View::Observatory => self
                .observatory
                .fetch(id, &query::url(obs::API, &self.query)),
        };
        self.effects.push(Effect::Fetch(fetch));
    }

    /// セッションの画面か。
    fn session(&self) -> Option<&str> {
        query::one(&self.query, "session")
    }

    /// 画面の今の状態。
    pub fn status(&self) -> Status {
        let (view, usage, load) = match self.view {
            View::Observatory => (
                "observatory",
                self.observatory.state(),
                match self.observatory.data().map(|o| &o.load) {
                    Some(Section::Ready(_)) => "ready",
                    Some(Section::Failed(_)) => "failed",
                    None => "",
                },
            ),
            View::Dashboard if self.session().is_some() => ("session", self.usage.state(), ""),
            View::Dashboard => ("dashboard", self.usage.state(), ""),
        };
        Status {
            state: "ready",
            lang: self.lang.id(),
            view,
            usage,
            load,
        }
    }

    /// 描く: 上の帯に製品の名とバージョンと 3 つの見方の名、その下に今の見方（「概要」（セッションの画面なら、そのセッションだけの
    /// 概要）か「負荷との比較」）。レポート（`/paper`）を押すと、今の URL の引数のままレポートへ移る（server の頁を開く）。「概要」と「負荷との比較」の
    /// 間は、引数のまま履歴に積んで移る（「負荷との比較」へは `session` を外す）。
    pub fn ui(&mut self, ui: &mut Ui) {
        i18n::set(self.lang);
        let mut asks = Vec::new();
        let mut switch = None;
        Panel::top("bar").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(NAME).size(17.0));
                let version = t_with("version", [("version", VERSION.into())]);
                ui.label(RichText::new(version).small().color(theme::MUTE));
                ui.separator();
                let watching = self.view == View::Observatory;
                // 「概要」。セッションの画面からは、押すと「概要」へ戻る。「負荷との比較」からは、引数のまま「概要」へ。
                let dashboard = ui.add(Button::selectable(!watching, t("view-dashboard")));
                if dashboard.clicked() {
                    if watching {
                        switch = Some((View::Dashboard, self.query.clone()));
                    } else if self.session().is_some() {
                        asks.push(Ask::Go(Pairs::new()));
                    }
                }
                if ui.add(Button::selectable(false, t("view-paper"))).clicked() {
                    let url = query::url(PAPER, &self.query);
                    self.effects.push(Effect::Open(url));
                }
                let observatory = ui.add(Button::selectable(watching, t("view-observatory")));
                if observatory.clicked() && !watching {
                    switch = Some((View::Observatory, without_session(&self.query)));
                }
            });
        });
        let mut reload = false;
        CentralPanel::default().show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                // 直に決めた期間（`from`・`to`）は、読めた答えの窓を札の横に出す。
                let custom = match self.view {
                    View::Dashboard => self
                        .usage
                        .data()
                        .filter(|u| u.period.is_none())
                        .map(|u| u.window),
                    View::Observatory => self
                        .observatory
                        .data()
                        .filter(|o| o.period.is_none())
                        .map(|o| Window {
                            from: o.window.from * 1000,
                            to: o.window.to * 1000,
                        }),
                };
                dashboard::filters(ui, &self.query, custom, &self.projects, &mut asks);
                reload = match self.view {
                    View::Dashboard => remote(ui, &self.usage, |ui, usage| {
                        dashboard::show(ui, usage, self.opened.as_deref(), &mut asks);
                    }),
                    View::Observatory => remote(ui, &self.observatory, observatory::show),
                };
            });
        });
        if reload {
            self.reload();
        }
        if let Some((view, pairs)) = switch {
            // 引数が同じでも、見方が替われば履歴に積む。
            self.view = view;
            self.push(pairs);
            return;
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
        self.push(pairs);
    }

    /// 今の見方の path と引数 `pairs` の URL を履歴に積み、読む。
    fn push(&mut self, mut pairs: Pairs) {
        pairs.sort_by_key(|(name, _)| NAMES.iter().position(|n| n == name));
        let url = query::url(self.view.path(), &pairs);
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
