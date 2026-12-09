use std::fs::{self, OpenOptions};

use axum::{Json, Router, extract::State, http::HeaderMap, response::Html, routing::get};
use chrono::Utc;
use clap::{Args, Parser};
use serde::{Deserialize, Serialize};
use std::io::Write;
use tokio::net::TcpListener;

#[derive(Parser, Debug, Serialize, Deserialize, Clone)]
#[command(author, version, about)]
struct Cli {
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
    #[arg(short, long, default_value = "3000")]
    port: u16,
    #[arg(short, long, default_value = "false")]
    debug: bool,
}

#[derive(Parser, Debug, Serialize, Deserialize, Clone)]
#[command(author, version, about)]
struct Config {
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
    #[arg(short, long, default_value = "3000")]
    port: u16,
    #[arg(short, long, default_value = "false")]
    debug: bool,

    #[command(flatten, next_help_heading = "Rendering configuration")]
    rendering: RenderingConfig,

    #[command(flatten, next_help_heading = "Logging configuration")]
    logging: LoggingConfig,
}

#[derive(Debug, Serialize, Deserialize, Clone, Args)]
struct LoggingConfig {
    #[arg(long, default_value = "events.log")]
    log_file: String,
    #[arg(long, value_enum, default_value = "File")]
    log_location: LogLocation,
}

#[derive(Debug, Serialize, Deserialize, Clone, Args)]
struct RenderingConfig {
    #[arg(long, default_value = "index.html")]
    index_file: String,
    #[arg(long, value_enum, default_value = "Html")]
    response: IndexType,
}

#[derive(Debug, Serialize, Deserialize, Clone, clap::ValueEnum)]
enum IndexType {
    Html,
    Json,
}

#[derive(Debug, Serialize, Deserialize, Clone, clap::ValueEnum)]
enum LogLocation {
    File,
    Console,
}

#[derive(Clone)]
struct AppState {
    config: Config,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
struct JsonResponse {
    timestamp: String,
}

#[tokio::main]
async fn main() {
    let config = parse_toml_config("config.toml").await.unwrap();
    let app = new_app(&config).await.with_state(AppState {
        config: config.clone(),
    });

    let address = build_address(config.host, config.port);

    start_server(app, address).await.unwrap();
}

fn build_address(host: String, port: u16) -> String {
    format!("{}:{}", host, port)
}

async fn start_server(app: Router, address: String) -> Result<(), Box<dyn std::error::Error>> {
    let listener = new_listener(address).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

async fn new_listener(address: String) -> Result<TcpListener, Box<dyn std::error::Error>> {
    let listener = TcpListener::bind(address).await.unwrap();
    println!("Listening on {}", listener.local_addr().unwrap());
    Ok(listener)
}

async fn new_app(config: &Config) -> Router<AppState> {
    match config.rendering.response {
        IndexType::Html => Router::new().route("/", get(html_root_handler)),
        IndexType::Json => Router::new().route("/", get(json_root_handler)),
    }
}

async fn html_root_handler(State(state): State<AppState>, headers: HeaderMap) -> Html<String> {
    let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let index_html = match fs::read_to_string("index.Html") {
        Ok(html) => html.replace("{{now}}", &now),
        Err(_) => "<h1>Error reading index.Html</h1>".to_string(),
    };

    if state.config.debug {
        log_event("html", "root_handler", &now, headers);
    }
    Html(index_html)
}

async fn json_root_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Json<JsonResponse> {
    let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    if state.config.debug {
        log_event("json", "root_handler", &now, headers);
    }
    Json(JsonResponse { timestamp: now })
}

fn log_event(reder_type: &str, event: &str, timestamp: &str, headers: HeaderMap) {
    let mut file = OpenOptions::new()
        .append(true)
        .create(true)
        .open("events.log")
        .unwrap();

    writeln!(
        file,
        "{} - {} - {} - {:?}",
        reder_type, event, timestamp, headers
    )
    .unwrap();
}

async fn parse_toml_config(config_file: &str) -> Result<Config, Box<dyn std::error::Error>> {
    let config_str = fs::read_to_string(config_file)?;
    let mut config: Config = toml::from_str(&config_str)?;

    let args = Cli::parse();

    if args.debug != config.debug {
        config.debug = args.debug;
    }

    if args.host != config.host {
        config.host = args.host;
    }

    if args.port != config.port {
        config.port = args.port;
    }

    Ok(config)
}
