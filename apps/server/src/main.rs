use std::sync::Arc;

use stopdividingbyfour_registry::ModelCatalog;
use stopdividingbyfour_server::{router, App, Config, HfCache};
use tokio::net::TcpListener;

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env()?;
    let mut catalog = ModelCatalog::read(&config.catalog_dir)?;
    if let Some(path) = &config.sources {
        catalog = catalog.with_sources(path)?;
    }
    let hf_cache = HfCache::new(
        config.cache_dir,
        config.cache_bytes,
        config.cache_idle,
        config.max_concurrent_loads,
    );
    let app = App::new(
        catalog,
        hf_cache,
        config.max_concurrent_requests,
        config.body_limit_bytes,
        config.body_timeout,
        config.openai_upstream,
        config.anthropic_upstream,
    )?;
    let state = Arc::new(
        app.with_mistral_upstream(config.mistral_upstream)
            .with_grok_upstream(config.grok_upstream)
            .with_gemini_upstream(config.gemini_upstream)
            .with_count_api_fallback(config.count_api_fallback),
    );
    let listener = TcpListener::bind(&config.bind_addr).await?;
    eprintln!("Listening on {}", listener.local_addr()?);
    let app = router(state.clone());
    let maintenance = tokio::spawn(async move { state.hf_cache.maintain().await });
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    maintenance.abort();
    Ok(())
}
