use std::sync::Arc;

use axum::{
    http::Method,
    routing::{get, post},
    Router,
};
use tower_http::cors::{Any, CorsLayer};
use tracing::{info, level_filters::LevelFilter};
use tracing_subscriber::{fmt, EnvFilter, Registry};
use tracing_subscriber::layer::SubscriberExt;

mod alerts;
mod database;
mod efficiency;
mod models;
mod routes;
mod simulation;

use alerts::{AlertConfig, AlertManager};
use database::ClickHouseClient;
use routes::AppState;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"))
        .add_directive(LevelFilter::INFO.into());

    let subscriber = Registry::default()
        .with(filter)
        .with(fmt::layer().with_target(true).with_level(true));
    tracing::subscriber::set_global_default(subscriber)?;

    info!("Starting Watermill Backend Service...");

    let clickhouse_url = std::env::var("CLICKHOUSE_URL")
        .unwrap_or_else(|_| "http://localhost:8123".to_string());
    let clickhouse_db = std::env::var("CLICKHOUSE_DB")
        .unwrap_or_else(|_| "watermill_db".to_string());

    let db = match ClickHouseClient::new(&clickhouse_url, &clickhouse_db) {
        Ok(client) => {
            info!("ClickHouse client initialized at {}", clickhouse_url);
            client
        }
        Err(e) => {
            panic!("Failed to initialize ClickHouse client: {}", e);
        }
    };

    let mqtt_host = std::env::var("MQTT_HOST")
        .unwrap_or_else(|_| "localhost".to_string());
    let mqtt_port: u16 = std::env::var("MQTT_PORT")
        .unwrap_or_else(|_| "1883".to_string())
        .parse()
        .unwrap_or(1883);

    let alert_config = AlertConfig {
        broker_host: mqtt_host.clone(),
        broker_port: mqtt_port,
        client_id: "watermill-backend".to_string(),
        topic_prefix: "watermill/alerts".to_string(),
        username: std::env::var("MQTT_USERNAME").ok(),
        password: std::env::var("MQTT_PASSWORD").ok(),
        ..Default::default()
    };

    let alert_manager = match AlertManager::new(alert_config) {
        Ok(mut manager) => {
            match manager.connect().await {
                Ok(_) => info!("MQTT alert manager connected to {}:{}", mqtt_host, mqtt_port),
                Err(e) => {
                    tracing::warn!("Failed to connect to MQTT: {}. Alerts will be logged only.", e);
                }
            }
            manager
        }
        Err(e) => {
            tracing::warn!("Failed to create alert manager: {}. Alerts disabled.", e);
            AlertManager::new(AlertConfig::default())?
        }
    };

    let app_state = Arc::new(AppState {
        db: Arc::new(db),
        alert_manager: Arc::new(alert_manager),
        simulators: parking_lot::Mutex::new(std::collections::HashMap::new()),
        analyzers: parking_lot::Mutex::new(std::collections::HashMap::new()),
    });

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE, Method::OPTIONS])
        .allow_headers(Any);

    let app = Router::new()
        .route("/health", get(routes::health_handler))
        .route("/api/sensor/ingest", post(routes::ingest_sensor_data))
        .route("/api/sensor/batch", post(routes::batch_ingest))
        .route("/api/sensor/data", get(routes::get_sensor_data))
        .route("/api/sensor/latest", get(routes::get_latest_reading))
        .route("/api/efficiency", get(routes::get_efficiency_metrics))
        .route("/api/efficiency/analyze", post(routes::analyze_efficiency))
        .route("/api/alerts", get(routes::get_alerts))
        .route("/api/simulation/params", get(routes::get_simulation_params))
        .route("/api/simulation/params", post(routes::update_simulation_params))
        .route("/api/simulation/state", get(routes::get_simulation_state))
        .route("/api/simulation/run", post(routes::run_simulation))
        .route("/api/devices", get(routes::get_devices))
        .layer(cors)
        .with_state(app_state);

    let host = std::env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
    let port: u16 = std::env::var("PORT")
        .unwrap_or_else(|_| "8080".to_string())
        .parse()
        .unwrap_or(8080);

    let listener = tokio::net::TcpListener::bind(format!("{}:{}", host, port)).await?;
    info!("Watermill Backend Service started on {}:{}", host, port);
    info!("API endpoints:");
    info!("  GET  /health - Health check");
    info!("  POST /api/sensor/ingest - Ingest single sensor reading");
    info!("  POST /api/sensor/batch - Batch ingest sensor readings");
    info!("  GET  /api/sensor/data - Query sensor data");
    info!("  GET  /api/sensor/latest - Get latest sensor reading");
    info!("  GET  /api/efficiency - Query efficiency metrics");
    info!("  POST /api/efficiency/analyze - Analyze efficiency matrix");
    info!("  GET  /api/alerts - Query alerts");
    info!("  GET  /api/simulation/params - Get simulation parameters");
    info!("  POST /api/simulation/params - Update simulation parameters");
    info!("  GET  /api/simulation/state - Get simulation state");
    info!("  POST /api/simulation/run - Run simulation cycle");
    info!("  GET  /api/devices - List devices");

    axum::serve(listener, app).await?;

    Ok(())
}
