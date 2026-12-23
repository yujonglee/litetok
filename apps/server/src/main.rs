use std::sync::Arc;

use stopdividingbyfour_registry::ModelCatalog;
use stopdividingbyfour_server::{router, App, Config};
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
    let app = App::new(
        catalog,
        config.max_concurrent_requests,
        config.body_limit_bytes,
        config.body_timeout,
        config.upstreams,
    )?;
    let state = Arc::new(app);
    let listener = TcpListener::bind(&config.bind_addr).await?;
    eprintln!("Listening on {}", listener.local_addr()?);
    axum::serve(listener, router(state))
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}
