//! Starts the salon on this computer. Hand-written; the business is in the .am files.
use axum::{Router, response::Html, routing::get};
use local::Local;
use salon::common::am_router;

mod local;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // In target/, so that it stays out of the files amc compares. Delete it to start over.
    let local = Local("target/salon.db".into());
    std::fs::create_dir_all("target")?;
    local.prepare(chrono::Utc::now().fixed_offset())?;

    let app = Router::new().route("/", get(|| async { Html(include_str!("page.html")) })).merge(am_router::routes(local));
    let port = std::env::var("PORT").unwrap_or("3000".into());
    let listener = tokio::net::TcpListener::bind(format!("127.0.0.1:{port}")).await?;
    println!("The salon is open: http://localhost:{port}   (Ctrl+C to stop)");
    axum::serve(listener, app).await?;
    Ok(())
}
