use std::sync::Arc;

use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use chrono::Utc;
use parking_lot::Mutex;
use serde::Deserialize;
use tracing::{debug, error, info, warn};

use crate::database::ClickHouseClient;
use crate::messages::{ModuleMessage, ModuleSender};
use crate::dtu_receiver::DtuReceiver;
use crate::models::*;
use crate::ModuleChannels;

pub struct AppState {
    pub db: Arc<ClickHouseClient>,
    pub dtu_receiver: Arc<tokio::sync::Mutex<DtuReceiver>>,
    pub channels: ModuleChannels,
    pub simulators: Mutex<std::collections::HashMap<String, crate::simulation::DynamicsSimulator>>,
    pub analyzers: Mutex<std::collections::HashMap<String, crate::efficiency::CrushingAnalyzer>>,
}

#[derive(Debug, Deserialize)]
pub struct SensorQuery {
    pub device_id: Option<String>,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct DeviceParam {
    pub device_id: String,
}

pub async fn health_handler() -> impl IntoResponse {
    Json(ApiResponse {
        success: true,
        data: Some(serde_json::json!({"status": "healthy", "timestamp": Utc::now().to_rfc3339()})),
        message: "Service is running".to_string(),
        request_id: uuid::Uuid::new_v4().to_string(),
    })
}

pub async fn ingest_sensor_data(
    State(state): State<Arc<AppState>>,
    Json(reading): Json<SensorReading>,
) -> impl IntoResponse {
    debug!("Ingesting sensor data for device: {}", reading.device_id);

    let mut dtu = state.dtu_receiver.lock().await;

    match dtu.process_single_reading(reading.clone()).await {
        Ok(validated) => {
            (
                StatusCode::OK,
                Json(ApiResponse::success(serde_json::json!({
                    "received": true,
                    "validated": true,
                    "device_id": reading.device_id,
                    "received_at": validated.received_at.to_rfc3339(),
                    "errors": [] as [String; 0]
                }))),
            )
        }
        Err(errors) => {
            warn!("Sensor data validation failed for {}: {:?}", reading.device_id, errors);
            (
                StatusCode::BAD_REQUEST,
                Json(ApiResponse::<()>::error(&format!("Validation failed: {:?}", errors))),
            )
        }
    }
}

pub async fn batch_ingest(
    State(state): State<Arc<AppState>>,
    Json(readings): Json<Vec<SensorReading>>,
) -> impl IntoResponse {
    if readings.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(ApiResponse::<()>::error("Empty batch")),
        );
    }

    let mut dtu = state.dtu_receiver.lock().await;

    let (success, failures) = dtu.process_batch_readings(readings).await;

    if !failures.is_empty() {
        warn!(
            "Batch ingest completed with {} failures out of {}",
            failures.len(),
            success.len() + failures.len()
        );
    }

    (
        StatusCode::OK,
        Json(ApiResponse::success(serde_json::json!({
            "success_count": success.len(),
            "failure_count": failures.len(),
            "total": success.len() + failures.len(),
            "failures": failures.iter().map(|(idx, errs)| serde_json::json!({
                "index": idx,
                "errors": errs
            })).collect::<Vec<_>>()
        }))),
    )
}

pub async fn get_sensor_data(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SensorQuery>,
) -> impl IntoResponse {
    let params = QueryParams {
        device_id: query.device_id,
        start_time: query.start_time.and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok().map(|d| d.with_timezone(&Utc))),
        end_time: query.end_time.and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok().map(|d| d.with_timezone(&Utc))),
        limit: query.limit,
    };

    match state.db.query_sensor_data(&params).await {
        Ok(data) => (
            StatusCode::OK,
            Json(ApiResponse::success(serde_json::json!({
                "count": data.len(),
                "records": data
            }))),
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::<()>::error(&format!("Query error: {}", e))),
        ),
    }
}

pub async fn get_efficiency_metrics(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SensorQuery>,
) -> impl IntoResponse {
    let params = QueryParams {
        device_id: query.device_id,
        start_time: query.start_time.and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok().map(|d| d.with_timezone(&Utc))),
        end_time: query.end_time.and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok().map(|d| d.with_timezone(&Utc))),
        limit: query.limit,
    };

    match state.db.query_efficiency_metrics(&params).await {
        Ok(data) => (
            StatusCode::OK,
            Json(ApiResponse::success(serde_json::json!({
                "count": data.len(),
                "records": data
            }))),
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::<()>::error(&format!("Query error: {}", e))),
        ),
    }
}

pub async fn get_alerts(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SensorQuery>,
) -> impl IntoResponse {
    let params = QueryParams {
        device_id: query.device_id.clone(),
        start_time: query.start_time.and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok().map(|d| d.with_timezone(&Utc))),
        end_time: query.end_time.and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok().map(|d| d.with_timezone(&Utc))),
        limit: query.limit,
    };

    match state.db.query_alerts(&params).await {
        Ok(alerts) => {
            let mut all_alerts = alerts;
            all_alerts.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));

            if let Some(limit) = query.limit {
                all_alerts.truncate(limit);
            }

            (
                StatusCode::OK,
                Json(ApiResponse::success(serde_json::json!({
                    "count": all_alerts.len(),
                    "records": all_alerts
                }))),
            )
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::<()>::error(&format!("Query error: {}", e))),
        ),
    }
}

pub async fn get_simulation_params(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DeviceParam>,
) -> impl IntoResponse {
    match state.db.get_simulation_params(&query.device_id).await {
        Ok(Some(params)) => (
            StatusCode::OK,
            Json(ApiResponse::success(params)),
        ),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(ApiResponse::<()>::error("Simulation parameters not found")),
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::<()>::error(&format!("Database error: {}", e))),
        ),
    }
}

pub async fn update_simulation_params(
    State(state): State<Arc<AppState>>,
    Json(params): Json<SimulationParams>,
) -> impl IntoResponse {
    match state.db.upsert_simulation_params(&params).await {
        Ok(_) => {
            let dtu = state.dtu_receiver.lock().await;
            if let Err(e) = dtu.broadcast_params_update(params.clone()).await {
                error!("Failed to broadcast params update to modules: {}", e);
            }

            (
                StatusCode::OK,
                Json(ApiResponse::success(params)),
            )
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::<()>::error(&format!("Failed to update params: {}", e))),
        ),
    }
}

pub async fn get_simulation_state(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DeviceParam>,
) -> impl IntoResponse {
    let simulators = state.simulators.lock();
    let analyzer = state.analyzers.lock();

    let sim_state = simulators.get(&query.device_id).map(|s| s.state().clone());
    let current_size = analyzer.get(&query.device_id).map(|a| a.current_particle_size());

    match (sim_state, current_size) {
        (Some(mut state), Some(size)) => {
            state.current_particle_size = size;
            (StatusCode::OK, Json(ApiResponse::success(state)))
        }
        (Some(state), None) => (StatusCode::OK, Json(ApiResponse::success(state))),
        _ => (
            StatusCode::NOT_FOUND,
            Json(ApiResponse::<()>::error("Simulation not found for device")),
        ),
    }
}

pub async fn run_simulation(
    State(state): State<Arc<AppState>>,
    Json(req): Json<SimulationRequest>,
) -> impl IntoResponse {
    let mut simulators = state.simulators.lock();
    let simulator = simulators
        .entry(req.device_id.clone())
        .or_insert_with(|| {
            let params = SimulationParams::default();
            crate::simulation::DynamicsSimulator::new(params)
        });

    simulator.reset();
    let results = simulator.simulate_cycle(req.wheel_speed_rpm, req.steps);

    (
        StatusCode::OK,
        Json(ApiResponse::success(serde_json::json!({
            "device_id": req.device_id,
            "wheel_speed_rpm": req.wheel_speed_rpm,
            "steps": req.steps,
            "results": results
        }))),
    )
}

#[derive(Debug, serde::Deserialize)]
pub struct SimulationRequest {
    pub device_id: String,
    pub wheel_speed_rpm: f64,
    pub steps: usize,
}

#[derive(Debug, serde::Deserialize)]
pub struct ResetRequest {
    pub device_id: String,
}

pub async fn reset_simulation(
    State(state): State<Arc<AppState>>,
    Json(req): Json<ResetRequest>,
) -> impl IntoResponse {
    info!("Reset request for device: {}", req.device_id);

    {
        let mut simulators = state.simulators.lock();
        if let Some(sim) = simulators.get_mut(&req.device_id) {
            sim.reset();
        }

        let mut analyzers = state.analyzers.lock();
        if let Some(analyzer) = analyzers.get_mut(&req.device_id) {
            analyzer.reset();
        }
    }

    {
        let dtu = state.dtu_receiver.lock().await;
        if let Err(e) = dtu.broadcast_reset(req.device_id.clone()).await {
            error!("Failed to broadcast reset to modules: {}", e);
        }
    }

    (
        StatusCode::OK,
        Json(ApiResponse::success(serde_json::json!({
            "reset": true,
            "device_id": req.device_id
        }))),
    )
}

pub async fn analyze_efficiency(
    State(state): State<Arc<AppState>>,
    Json(req): Json<EfficiencyAnalysisRequest>,
) -> impl IntoResponse {
    let mut analyzers = state.analyzers.lock();
    let analyzer = analyzers
        .entry(req.device_id.clone())
        .or_insert_with(|| {
            let params = SimulationParams::default();
            crate::efficiency::CrushingAnalyzer::new(params)
        });

    let (speed_values, mass_values, efficiency_matrix) = analyzer.generate_efficiency_matrix(
        req.wheel_speed_range,
        req.pestle_mass_range,
        req.steps,
    );

    let mut max_eff = 0.0f64;
    let mut best_speed_idx = 0;
    let mut best_mass_idx = 0;

    for (i, row) in efficiency_matrix.iter().enumerate() {
        for (j, &eff) in row.iter().enumerate() {
            if eff > max_eff {
                max_eff = eff;
                best_speed_idx = i;
                best_mass_idx = j;
            }
        }
    }

    let result = EfficiencyAnalysisResult {
        device_id: req.device_id,
        optimal_speed: speed_values[best_speed_idx],
        optimal_mass: mass_values[best_mass_idx],
        max_efficiency: max_eff,
        efficiency_matrix,
        speed_values,
        mass_values,
    };

    (StatusCode::OK, Json(ApiResponse::success(result)))
}

pub async fn get_latest_reading(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DeviceParam>,
) -> impl IntoResponse {
    match state.db.get_latest_sensor_reading(&query.device_id).await {
        Ok(Some(reading)) => (StatusCode::OK, Json(ApiResponse::success(reading))),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(ApiResponse::<()>::error("No sensor data found")),
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::<()>::error(&format!("Database error: {}", e))),
        ),
    }
}

pub async fn get_devices(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let simulators = state.simulators.lock();
    let devices: Vec<String> = simulators.keys().cloned().collect();

    let default_devices = vec!["mill-001", "mill-002"];
    let mut all_devices = devices;
    for d in default_devices {
        if !all_devices.iter().any(|x| x == d) {
            all_devices.push(d.to_string());
        }
    }

    (
        StatusCode::OK,
        Json(ApiResponse::success(serde_json::json!({
            "devices": all_devices
        }))),
    )
}
