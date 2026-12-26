//! API の URL の引数を読む所。
//!
//! 引数の名は、画面の URL と同じ（画面は、自分の URL の引数を、そのまま API に渡す）。知らない名・名の重なり・読めない値は、
//! 名を書いた 400。空の値は、付けなかったのと同じに扱う。
use axum::http::{StatusCode, Uri};
use token_usage_view_core::clock;
use token_usage_view_core::query::{self, Pairs};
use token_usage_view_core::text::Text;
use token_usage_view_core::usage;

use crate::errors::Refusal;

/// 引数の誤り（400）。
pub fn invalid(why: Text) -> Refusal {
    Refusal {
        status: StatusCode::BAD_REQUEST,
        kind: "ValidationException",
        why,
    }
}

/// 引数（名と値の並び）。知らない名と、名の重なりは、読む時に断る。
pub struct Params(Pairs);

impl Params {
    /// `known` は付けられる名（どれも 1 つだけ）。
    pub fn read(uri: &Uri, known: &[&str]) -> Result<Self, Refusal> {
        let pairs = query::parse(uri.query().unwrap_or_default());
        for (i, (name, _)) in pairs.iter().enumerate() {
            let name = name.as_str();
            if !known.contains(&name) {
                return Err(invalid(
                    Text::new("params-unknown")
                        .with("name", name)
                        .with("known", known),
                ));
            }
            if query::one(&pairs[..i], name).is_some() {
                return Err(invalid(Text::new("params-once").with("name", name)));
            }
        }
        Ok(Self(pairs))
    }

    /// 名 `name` の値。
    pub fn one(&self, name: &str) -> Option<&str> {
        query::one(&self.0, name)
    }

    /// RFC 3339 の時刻の引数（UNIX のミリ秒）。
    pub fn time(&self, name: &str) -> Result<Option<i64>, Refusal> {
        self.one(name)
            .map(|text| {
                clock::parse(text)
                    .ok_or_else(|| invalid(Text::new("params-time").with("name", name)))
            })
            .transpose()
    }

    /// castlist のセッションの id の引数（[`usage::is_session_id`]。小文字の UUID）。形の違う id は、castlist に聞かずに断る。
    pub fn session(&self, name: &str) -> Result<Option<&str>, Refusal> {
        self.one(name)
            .map(|id| {
                usage::is_session_id(id)
                    .then_some(id)
                    .ok_or_else(|| invalid(Text::new("params-session").with("id", id)))
            })
            .transpose()
    }
}
