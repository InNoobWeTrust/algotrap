//! Stdio MCP server (4 grouped market tools) and `render-chart` CLI utility.

mod capabilities;
mod chart_cli;
mod mcp;

use algotrap_core::exchange::bingx::BingXClient;
use capabilities::market::profiles::TickerProfiles;
use mcp::server::DataServer;
use rmcp::{ServiceExt, transport::stdio};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("render-chart") {
        if let Err(err) = chart_cli::run(&args[1..]).await {
            eprintln!("render-chart error: {err}");
            std::process::exit(1);
        }
        return;
    }

    let profiles = TickerProfiles::from_env().unwrap_or_else(|err| {
        eprintln!("{err}");
        std::process::exit(1);
    });
    let service = match DataServer::new(BingXClient::default(), profiles)
        .serve(stdio())
        .await
    {
        Ok(service) => service,
        Err(err) => {
            eprintln!("MCP server error: {err}");
            std::process::exit(1);
        }
    };
    if let Err(err) = service.waiting().await {
        eprintln!("MCP server wait error: {err}");
        std::process::exit(1);
    }
}
