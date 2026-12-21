use std::sync::Arc;

use stopdividingbyfour_registry::ModelCatalog;
use stopdividingbyfour_server::{router, App, Config, TokenizerCache};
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
    let catalog = ModelCatalog::read(&config.catalog_dir)?;
    let cache = TokenizerCache::new(
        config.cache_dir,
        config.cache_bytes,
        config.cache_idle,
        config.max_concurrent_loads,
    );
    let state = Arc::new(App::new(
        catalog,
        cache,
        config.max_concurrent_requests,
        config.body_limit_bytes,
        config.body_timeout,
        config.openai_upstream,
        config.anthropic_upstream,
    ));
    let listener = TcpListener::bind(&config.bind_addr).await?;
    eprintln!("Listening on {}", listener.local_addr()?);
    let app = router(state.clone());
    let maintenance = tokio::spawn(async move { state.cache.maintain().await });
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    maintenance.abort();
    Ok(())
}
