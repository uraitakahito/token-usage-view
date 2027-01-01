//! token-usage-view の server: AI のトークンの使用量を見せる画面を配る所。
//!
//! 今あるのは: 設定（[`config`]）・アクセス制御の層（`guard.rs`）・`/healthz`・画面を配るパス（`/` と、その script・style・wasm・
//! tab の印。`web.rs`）・画面と一緒に配る物の許しの文（`/licenses/<名>`。`licenses.rs`）・画面が読むパス（`/api/usage`。
//! `usage.rs`。castlist の使用量の行を読んで、芯の計算で画面の形にして返す。呼ぶ所は `upstream.rs`。引数は `params.rs`）・
//! レポート（`/paper`。`paper.rs`。同じ答えから HTML と SVG を組んで返す）・「負荷との比較」の読む道（`/api/observatory`。`observatory.rs`。
//! 使用量の行と、host の負荷の Prometheus の load を、同じ時間の軸で返す。「負荷との比較」の画面は `/` と同じ HTML を `/observatory` で配る）。
//! data は持たない（読んだ答えも控えない）。鍵も token も持たない。
pub mod config;
mod errors;
mod guard;
mod licenses;
mod observatory;
mod paper;
mod params;
mod upstream;
mod usage;
mod web;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::Path;
use axum::http::{HeaderMap, header};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use tower_http::compression::CompressionLayer;

use crate::upstream::Upstreams;

pub use crate::licenses::{DEFAULT_DIR as DEFAULT_LICENSES_DIR, HTML_CSP as LICENSES_HTML_CSP};

/// 画面の応答に付ける Content-Security-Policy。script と style は、token-usage-view 自身が配る file だけを許す。
/// 画面は WebAssembly で配るので、`'wasm-unsafe-eval'` で wasm を組んで動かすことだけを許す。
/// JavaScript の `eval`（`'unsafe-eval'`）と inline の script・`<style>` は許さない。
/// 要素の `style` 属性だけは `style-src-attr 'unsafe-inline'` で許す。egui の Web バージョン（eframe 0.38）は、文字の入力を受ける
/// 見えない要素などの位置を `style` 属性に書くため（断ると console に CSP の違反が出る）。
pub const CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; style-src-attr 'unsafe-inline'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

/// レポート（`/paper`。server が組む HTML）の Content-Security-Policy。script は 1 つも許さない。style は自分の配る
/// `/paper.css` だけ（inline の `<style>` も `style` 属性も許さない。色と大きさは class と SVG の属性で書く）。
/// [`guard`] の層は、自分の CSP を付けた答えには [`CSP`] を重ねない。
pub const PAPER_CSP: &str = "default-src 'none'; style-src 'self'; img-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

/// 1 つの問い合わせにかけてよい長さ。過ぎれば 503 `Unavailable` で返す（呼ぶ先を待つのは、1 度に
/// [`upstream::TIMEOUT`] の 4 秒まで）。
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// 本文の上限（axum の既定と同じ 2 MiB）。超えれば 413 `PayloadTooLarge` で返す。
pub const BODY_LIMIT: usize = 2 * 1024 * 1024;

/// アクセス制御の層・許しの文のパス・画面が読むパスの設定（既定は、それぞれの定数。試験は短くする・folder や聞く先を替える）。
#[derive(Clone, Debug)]
pub struct Config {
    /// 1 つの問い合わせにかけてよい長さ（既定は [`REQUEST_TIMEOUT`]）。
    pub timeout: Duration,
    /// `/licenses/<名>` が読む folder（既定は [`DEFAULT_LICENSES_DIR`]。image の `/licenses`）。
    pub licenses_dir: PathBuf,
    /// castlist の API の聞く先（`http://<host>:<port>`。既定は [`config::DEFAULT_CASTLIST_URL`]）。
    pub castlist: String,
    /// host の負荷の Prometheus の HTTP API の聞く先（`http://<host>:<port>`。無ければ「負荷との比較」の load を読まない。既定は無い）。
    pub prometheus: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            timeout: REQUEST_TIMEOUT,
            licenses_dir: PathBuf::from(DEFAULT_LICENSES_DIR),
            castlist: config::DEFAULT_CASTLIST_URL.to_owned(),
            prometheus: None,
        }
    }
}

impl Config {
    /// 読んだ設定（環境変数）の聞く先を使う設定。ほかは既定。
    pub fn from_settings(settings: &config::Settings) -> Self {
        Self {
            castlist: settings.castlist.url(),
            prometheus: settings.prometheus.as_ref().map(config::Upstream::url),
            ..Self::default()
        }
    }
}

/// 動かす Router。
pub fn app() -> Router {
    app_with(Config::default())
}

/// 動かす Router（設定を渡す）。
pub fn app_with(config: Config) -> Router {
    let upstreams = Arc::new(Upstreams::new(
        &config.castlist,
        config.prometheus.as_deref(),
    ));
    let licenses_dir = Arc::new(config.licenses_dir);
    let mut router = Router::new()
        .route("/healthz", get(healthz))
        .route(
            licenses::PATH,
            get(move |Path(name): Path<String>| async move {
                licenses::serve(&licenses_dir, &name).await
            }),
        )
        .route(
            token_usage_view_core::usage::API,
            get(usage::usage).with_state(upstreams.clone()),
        )
        .route(
            token_usage_view_core::observatory::API,
            get(observatory::observatory).with_state(upstreams.clone()),
        )
        .route(
            token_usage_view_core::usage::PAPER,
            get(paper::paper).with_state(upstreams),
        )
        // 「負荷との比較」は、「概要」と同じ画面（同じ HTML と wasm）の 2 枚目。画面が path で見方を選ぶ。
        .route(
            token_usage_view_core::observatory::PATH,
            get(|headers: HeaderMap| web::serve(web::INDEX, headers)),
        );
    for (n, asset) in web::ASSETS.iter().enumerate() {
        router = router.route(
            asset.path,
            get(move |headers: HeaderMap| web::serve(n, headers)),
        );
    }
    router
        // 一番内に置く: パスの答え（画面の file・`/healthz`・`/api/…` の JSON など）だけを、`Accept-Encoding: gzip` の問いに gzip で返す。
        // アクセス制御の層が断る答えは縮めない。`HEAD` の本文を捨てる層（guard）より内なので、`HEAD` の header は `GET` と同じ。
        .layer(CompressionLayer::new())
        .layer(middleware::from_fn(guard::limit))
        .layer(middleware::from_fn_with_state(
            config.timeout,
            guard::timeout,
        ))
        .layer(middleware::from_fn(guard::guard))
        // 一番外に置く。guard が断った答えにも付く。
        .layer(middleware::from_fn(guard::stamp))
}

/// `GET /healthz`: token-usage-view 自身が生きているか。castlist には依らない。
async fn healthz() -> Response {
    let now = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default();
    let body = serde_json::json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "now": now,
        // 埋め込んだ画面が、build した物（built）か、代わりの物（placeholder）か。
        "web": web::KIND,
    });
    (
        [(header::CONTENT_TYPE, "application/json")],
        body.to_string(),
    )
        .into_response()
}
