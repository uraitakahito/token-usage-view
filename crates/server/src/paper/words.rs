//! レポートの字（日本語と英語）。画面（`crates/app`）と同じ訳の file（`crates/app/locales/<言語>/main.ftl`）を埋め込み、鍵で引く。
//!
//! - 言語は、問いの `Accept-Language` の初めの言葉で決める（[`Lang::from_header`]。画面がブラウザの言葉で決めるのと同じ決まり:
//!   `ja` で始まれば日本語、ほかは英語）。
//! - code が引くのは [`Words::t`]・[`Words::t_with`]（**鍵は、いつも字で書く**。画面の crate の試験 `tests/locales.rs` が、
//!   server の code の鍵と変数の名も、訳の file と突き合わせる）と、答えの訳（[`Text`]）を組む [`Words::text`]。
use std::sync::LazyLock;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use token_usage_view_core::text::{Arg, Text};

/// レポートの言語。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Ja,
    En,
}

impl Lang {
    /// id（`ja`・`en`。`<html lang>` に書く）。
    pub fn id(self) -> &'static str {
        match self {
            Self::Ja => "ja",
            Self::En => "en",
        }
    }

    /// `Accept-Language` の値（無ければ `None`）: 初めの言葉が `ja` で始まれば日本語、ほかは英語。
    pub fn from_header(value: Option<&str>) -> Self {
        let first = value
            .unwrap_or_default()
            .split([',', ';'])
            .next()
            .unwrap_or_default()
            .trim();
        if first.to_ascii_lowercase().starts_with("ja") {
            Self::Ja
        } else {
            Self::En
        }
    }

    fn source(self) -> &'static str {
        match self {
            Self::Ja => include_str!("../../../app/locales/ja/main.ftl"),
            Self::En => include_str!("../../../app/locales/en/main.ftl"),
        }
    }
}

/// 字を引く束（日本語・英語の順）。字は埋め込んだ物なので、読めなければ作りの誤り（panic）。
static BUNDLES: LazyLock<[FluentBundle<FluentResource>; 2]> =
    LazyLock::new(|| [Lang::Ja, Lang::En].map(bundle));

fn bundle(lang: Lang) -> FluentBundle<FluentResource> {
    let mut bundle = FluentBundle::new_concurrent(vec![lang.id().parse().expect("言語の名")]);
    // 差し込んだ値の前後に、向きを隔てる印（U+2068・U+2069）を入れない（写した字に、見えない字が混ざる）。
    bundle.set_use_isolating(false);
    let resource = FluentResource::try_new(lang.source().to_owned())
        .unwrap_or_else(|(_, errors)| panic!("{}.ftl を読めない: {errors:?}", lang.id()));
    bundle
        .add_resource(resource)
        .unwrap_or_else(|errors| panic!("{}.ftl の鍵が重なる: {errors:?}", lang.id()));
    bundle
}

/// 1 つの言語の字を引く物。
#[derive(Clone, Copy, Debug)]
pub struct Words {
    pub lang: Lang,
}

impl Words {
    /// 鍵 `key` の字（差し込みの無い字）。
    pub fn t(self, key: &str) -> String {
        self.must(key, &FluentArgs::new())
    }

    /// 鍵 `key` の字に、`args`（変数の名と値）を差し込んだ物。
    pub fn t_with<'a>(
        self,
        key: &str,
        args: impl IntoIterator<Item = (&'a str, FluentValue<'a>)>,
    ) -> String {
        self.must(key, &args.into_iter().collect())
    }

    fn must(self, key: &str, args: &FluentArgs<'_>) -> String {
        self.format(key, args).unwrap_or_else(|why| {
            debug_assert!(false, "{} の {key}: {why}", self.lang.id());
            key.to_owned()
        })
    }

    /// 答えに書いた訳（引けない鍵は、鍵と値をそのまま出す）。
    pub fn text(self, text: &Text) -> String {
        match text {
            Text::Plain(text) => text.clone(),
            Text::Keyed { key, values } => {
                let args = values
                    .iter()
                    .map(|(name, value)| (name.as_str(), self.arg(value)))
                    .collect();
                self.format(key, &args).unwrap_or_else(|_| text.to_string())
            }
        }
    }

    fn arg(self, value: &Arg) -> FluentValue<'static> {
        match value {
            Arg::Num(n) => FluentValue::from(*n),
            Arg::Str(text) => FluentValue::from(text.clone()),
            Arg::List { list } => FluentValue::from(list.join(&self.t("list-separator"))),
            Arg::Text(inner) => FluentValue::from(self.text(inner)),
        }
    }

    fn format(self, key: &str, args: &FluentArgs<'_>) -> Result<String, String> {
        let bundle = &BUNDLES[self.lang as usize];
        let pattern = bundle
            .get_message(key)
            .and_then(|message| message.value())
            .ok_or("鍵が無い")?;
        let mut errors = Vec::new();
        let text = bundle.format_pattern(pattern, Some(args), &mut errors);
        if errors.is_empty() {
            Ok(text.into_owned())
        } else {
            Err(format!("{errors:?}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 言葉は_accept_language_の初めの言葉で決める() {
        for (value, lang) in [
            (Some("ja-JP,ja;q=0.9,en;q=0.8"), Lang::Ja),
            (Some("JA"), Lang::Ja),
            (Some("en-US,ja;q=0.9"), Lang::En),
            (Some("fr"), Lang::En),
            (Some(""), Lang::En),
            (None, Lang::En),
        ] {
            assert_eq!(Lang::from_header(value), lang, "{value:?}");
        }
    }

    #[test]
    fn 画面と同じ訳の_file_から引き_答えの訳の中の訳も組む() {
        let (ja, en) = (Words { lang: Lang::Ja }, Words { lang: Lang::En });
        assert_eq!(ja.t("view-paper"), "レポート");
        assert_eq!(en.t("view-paper"), "Report");
        let why = Text::new("upstream-failed")
            .with("service", "castlist")
            .with("why", Text::new("upstream-slow"));
        assert!(
            en.text(&why)
                .starts_with("Cannot ask castlist (no answer in time)")
        );
        let known = Text::new("params-period").with("known", ["24h", "7d", "30d"]);
        assert_eq!(ja.text(&known), "引数 period は 24h・7d・30d のどれか");
        assert_eq!(ja.text(&Text::plain("断った訳")), "断った訳");
    }
}
