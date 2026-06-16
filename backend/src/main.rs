use std::sync::Arc;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
    routing::{get, post},
    Router,
};
use tower_http::cors::{Any, CorsLayer};
use tokio::sync::mpsc;
use tracing::{info, level_filters::LevelFilter};
use tracing_subscriber::{fmt, EnvFilter, Registry};
use tracing_subscriber::layer::SubscriberExt;
use metrics_exporter_prometheus::PrometheusBuilder;
use metrics::histogram;
use std::time::Instant;

mod alerts;
mod config_loader;
mod crushing_analyzer;
mod database;
mod database_writer;
mod dtu_receiver;
mod dynamics_simulator;
mod efficiency;
mod messages;
mod alarm_mqtt;
mod metrics;
mod models;
mod routes;
mod simulation;

use config_loader::{SYSTEM_CONFIG};
use database::ClickHouseClient;
use messages::{ModuleMessage, ModuleSender, ModuleReceiver};
use routes::AppState;

#[derive(Clone)]
pub struct ModuleChannels {
    pub dtu_receiver: ModuleSender,
    pub simulator_sender: ModuleSender,
    pub analyzer_sender: ModuleSender,
    pub alarm_sender: ModuleSender,
    pub db_writer_sender: ModuleSender,
}

impl ModuleChannels {
    pub fn shutdown_all(&self) {
        let senders = [
            &self.dtu_receiver,
            &self.simulator_sender,
            &self.analyzer_sender,
            &self.alarm_sender,
            &self.db_writer_sender,
        ];
        for sender in senders {
            let sender = sender.clone();
            tokio::spawn(async move {
                let _ = sender.send(ModuleMessage::Shutdown).await;
            });
        }
    }
}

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
    info!("Loading configuration files...");

    metrics::init_metrics();
    info!("Metrics system initialized");

    let prometheus_port: u16 = std::env::var("PROMETHEUS_PORT")
        .unwrap_or_else(|_| "9090".to_string())
        .parse()
        .unwrap_or(9090);

    let prometheus_handle = PrometheusBuilder::new()
        .with_http_listener(([0, 0, 0, 0], prometheus_port))
        .install_recorder()
        .expect("Failed to install Prometheus recorder");
    info!("Prometheus metrics exporter started on port {}", prometheus_port);

    let _ = &*config_loader::DYNAMICS_PARAMS;
    let _ = &*config_loader::PARTICLE_PARAMS;
    let _ = &*config_loader::SYSTEM_CONFIG;

    info!("Configuration loaded successfully");
    info!("Channel buffer sizes: dtu->sim={}, sim->analyzer={}, analyzer->alarm={}",
        SYSTEM_CONFIG.channels.dtu_to_simulator_buffer,
        SYSTEM_CONFIG.channels.simulator_to_analyzer_buffer,
        SYSTEM_CONFIG.channels.analyzer_to_alarm_buffer,
    );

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
    let db = Arc::new(db);

    let channel_config = &SYSTEM_CONFIG.channels;

    let (dtu_sender, dtu_receiver_rx) = mpsc::channel::<ModuleMessage>(channel_config.dtu_to_simulator_buffer);
    let (simulator_sender, simulator_rx) = mpsc::channel::<ModuleMessage>(channel_config.dtu_to_simulator_buffer);
    let (analyzer_sender, analyzer_rx) = mpsc::channel::<ModuleMessage>(channel_config.simulator_to_analyzer_buffer);
    let (alarm_sender, alarm_rx) = mpsc::channel::<ModuleMessage>(channel_config.analyzer_to_alarm_buffer);
    let (db_writer_sender, db_writer_rx) = mpsc::channel::<ModuleMessage>(channel_config.simulator_to_db_buffer);

    let channels = ModuleChannels {
        dtu_receiver: dtu_sender.clone(),
        simulator_sender: simulator_sender.clone(),
        analyzer_sender: analyzer_sender.clone(),
        alarm_sender: alarm_sender.clone(),
        db_writer_sender: db_writer_sender.clone(),
    };

    info!("Starting backend modules...");

    let dtu_sim_sender = simulator_sender.clone();
    let dtu_alarm_sender = alarm_sender.clone();
    tokio::spawn(async move {
        dtu_receiver::run_dtu_receiver(
            dtu_receiver_rx,
            dtu_sim_sender,
            dtu_alarm_sender,
        ).await;
    });

    let sim_analyzer_sender = analyzer_sender.clone();
    let sim_db_sender = db_writer_sender.clone();
    tokio::spawn(async move {
        dynamics_simulator::run_dynamics_simulator(
            simulator_rx,
            sim_analyzer_sender,
            sim_db_sender,
        ).await;
    });

    let analyzer_alarm_sender = alarm_sender.clone();
    let analyzer_db_sender = db_writer_sender.clone();
    tokio::spawn(async move {
        crushing_analyzer::run_crushing_analyzer(
            analyzer_rx,
            analyzer_alarm_sender,
            analyzer_db_sender,
        ).await;
    });

    let alarm_db_sender = Some(db_writer_sender.clone());
    tokio::spawn(async move {
        alarm_mqtt::run_alarm_mqtt(alarm_rx, alarm_db_sender).await;
    });

    let db_client_clone = db.clone();
    tokio::spawn(async move {
        database_writer::run_database_writer(db_writer_rx, db_client_clone).await;
    });

    info!("All backend modules started successfully");

    let dtu = dtu_receiver::DtuReceiver::new(simulator_sender.clone(), alarm_sender.clone());
    let dtu = Arc::new(tokio::sync::Mutex::new(dtu));

    let app_state = Arc::new(AppState {
        db: db.clone(),
        dtu_receiver: dtu.clone(),
        channels: channels.clone(),
        simulators: parking_lot::Mutex::new(std::collections::HashMap::new()),
        analyzers: parking_lot::Mutex::new(std::collections::HashMap::new()),
    });

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE, Method::OPTIONS])
        .allow_headers(Any);

    async fn metrics_handler() -> (StatusCode, [( &'static str, &'static str); 1], String) {
        match metrics_exporter_prometheus::PrometheusBuilder::new().build() {
            Ok(handle) => {
                (StatusCode::OK, [("Content-Type", "text/plain; charset=utf-8")], handle.render())
            }
            Err(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, [("Content-Type", "text/plain")], "Failed to render metrics".to_string())
            }
        }
    }

    async fn track_metrics<B>(req: Request<B>, next: axum::middleware::Next<B>) -> Result<axum::response::Response, StatusCode> {
        let start = Instant::now();
        let path = req.uri().path().to_string();
        let method = req.method().clone();

        let response = next.run(req).await;

        let duration = start.elapsed().as_secs_f64();
        let status = response.status().as_u16();

        histogram!(
            "http_request_duration_seconds",
            duration,
            &[
                ("method", method.as_str()),
                ("path", path.as_str()),
            ]
        );

        metrics::increment_http_request(method.as_str(), &path, status);

        Ok(response)
    }

    let app = Router::new()
        .route("/health", get(routes::health_handler))
        .route("/metrics", get(metrics_handler))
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
        .route("/api/simulation/reset", post(routes::reset_simulation))
        .route("/api/devices", get(routes::get_devices))
        .layer(axum::middleware::from_fn(track_metrics))
        .layer(cors)
        .with_state(app_state);

    let host = std::env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
    let port: u16 = std::env::var("PORT")
        .unwrap_or_else(|_| "8080".to_string())
        .parse()
        .unwrap_or(8080);

    let listener = tokio::net::TcpListener::bind(format!("{}:{}", host, port)).await?;
    info!("Watermill Backend Service started on {}:{}", host, port);
    info!("Module architecture:");
    info!("  [DTU Receiver] --sensor_data--> [Dynamics Simulator]");
    info!("                  --sensor_data--> [Alarm MQTT]");
    info!("  [Dynamics Simulator] --dynamics_result--> [Crushing Analyzer]");
    info!("                      --dynamics_result--> [Database Writer]");
    info!("  [Crushing Analyzer] --crushing_result--> [Database Writer]");
    info!("                      --alarm--> [Alarm MQTT]");
    info!("  [Alarm MQTT] --alarm--> [Database Writer]");
    info!("                  --mqtt--> external MQTT broker");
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
    info!("  POST /api/simulation/reset - Reset simulation");
    info!("  GET  /api/devices - List devices");

    axum::serve(listener, app).await?;

    info!("Server shutdown, sending stop signals to all modules...");
    channels.shutdown_all();

    Ok(())
}
