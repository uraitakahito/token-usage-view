//! token-usage-view の server を起こす binary（token-usage-view-server）。
//! - 設定は環境変数（[`token_usage_view::config`]）。形が違う・待ち受けられないなら、訳を出して起きない。
//! - 記録は stdout だけ（token-usage-view は data も volume も持たない）。使い方は stderr に出す。
//! - 止める合図（SIGTERM・SIGINT）で新しい問い合わせを断り、走っている物を終えてから閉じる。
use std::process::ExitCode;

use token_usage_view::config::Settings;
use token_usage_view_core::NAME;
use tokio::signal::unix::{SignalKind, signal};

#[tokio::main]
async fn main() -> ExitCode {
    if std::env::args().len() > 1 {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    tracing_subscriber::fmt().with_ansi(false).init();
    match serve().await {
        Ok(()) => {
            tracing::info!("{NAME} stopped");
            ExitCode::SUCCESS
        }
        Err(e) => {
            tracing::error!("{NAME}: {e}");
            ExitCode::FAILURE
        }
    }
}

const USAGE: &str = "使い方: token-usage-view-server（環境変数 TOKEN_USAGE_VIEW_LISTEN・TOKEN_USAGE_VIEW_CASTLIST_URL・TOKEN_USAGE_VIEW_PROMETHEUS_URL で起きる）";

/// 起きて、止める合図まで受け続ける。
async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let settings = Settings::from_env()?;
    // container の中では PID 1 になる。PID 1 は、受け口を作らないと止める合図を無視する。
    // 合図が来たら新しい問い合わせを断り、走っている物を終えてから閉じる。
    // 受け口は、待ち受ける前に作る。起きた行を見てすぐ合図を送る物（試験など）の合図も、受けてから閉じる（受け口の無い
    // 間に来ると、合図の既定のとおり殺される）。待ち受ける間に来た合図は、待ち受けた後に受けて、すぐ閉じる。
    let mut term = signal(SignalKind::terminate())?;
    let mut int = signal(SignalKind::interrupt())?;
    let listener = tokio::net::TcpListener::bind(&settings.listen)
        .await
        .map_err(|e| {
            format!(
                "TOKEN_USAGE_VIEW_LISTEN（{}）で待ち受けられない: {e}",
                settings.listen
            )
        })?;
    // 待ち受けた所を出す（port を 0 にして空いた port を取らせた時も、取れた port が読める）。
    // 聞く先（castlist・Prometheus）には、起きる時には聞かない（画面が読む時に聞く）。Prometheus の設定が無ければ `-`。
    let prometheus = settings.prometheus.as_ref().map(|p| p.url());
    tracing::info!(
        "{NAME} {} listen={} castlist={} prometheus={}",
        env!("CARGO_PKG_VERSION"),
        listener.local_addr()?,
        settings.castlist.url(),
        prometheus.as_deref().unwrap_or("-"),
    );
    let app = token_usage_view::app_with(token_usage_view::Config::from_settings(&settings));
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let name = tokio::select! {
                _ = term.recv() => "SIGTERM",
                _ = int.recv() => "SIGINT",
            };
            tracing::info!("signal {name}");
        })
        .await?;
    Ok(())
}
