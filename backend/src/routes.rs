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
use tracing::debug;

use crate::alerts::AlertManager;
use crate::database::ClickHouseClient;
use crate::efficiency::CrushingAnalyzer;
use crate::models::*;
use crate::simulation::DynamicsSimulator;

pub struct AppState {
    pub db: Arc<ClickHouseClient>,
    pub alert_manager: Arc<AlertManager>,
    pub simulators: Mutex<std::collections::HashMap<String, DynamicsSimulator>>,
    pub analyzers: Mutex<std::collections::HashMap<String, CrushingAnalyzer>>,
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

    if let Err(e) = state.db.insert_sensor_reading(&reading).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::<()>::error(&format!("Database error: {}", e))),
        );
    }

    process_alerts(&state, &reading).await;

    let mut simulators = state.simulators.lock();
    let simulator = simulators
        .entry(reading.device_id.clone())
        .or_insert_with(|| {
            let params = SimulationParams::default();
            DynamicsSimulator::new(params)
        });

    let step = simulator.step(1.0 / 60.0, reading.water_wheel_speed);

    let mut analyzers = state.analyzers.lock();
    let analyzer = analyzers
        .entry(reading.device_id.clone())
        .or_insert_with(|| {
            let params = SimulationParams::default();
            CrushingAnalyzer::new(params)
        });

    if step.is_pounding && step.impact_energy > 0.0 {
        let result = analyzer.process_impact(step.impact_energy, 1.0 / 60.0);
        if let Err(e) = state.db.insert_efficiency_metrics(&result.metrics).await {
            debug!("Failed to insert efficiency metrics: {}", e);
        }
    }

    (
        StatusCode::OK,
        Json(ApiResponse::success(serde_json::json!({
            "received": true,
            "device_id": reading.device_id,
            "simulation_step": {
                "pestle_position": step.pestle_position,
                "pounding_force": step.pounding_force,
                "is_pounding": step.is_pounding,
            }
        }))),
    )
}

async fn process_alerts(state: &Arc<AppState>, reading: &SensorReading) {
    let device_id = &reading.device_id;

    state
        .alert_manager
        .check_and_alert_over_speed(device_id, reading.water_wheel_speed)
        .await;

    state
        .alert_manager
        .check_and_alert_high_temp(device_id, reading.temperature)
        .await;

    state
        .alert_manager
        .check_and_alert_abnormal_vibration(device_id, reading.vibration)
        .await;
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

    let db_alerts = match state.db.query_alerts(&params).await {
        Ok(a) => a,
        Err(e) => {
            debug!("Failed to query alerts from DB: {}", e);
            Vec::new()
        }
    };

    let recent_alerts = state
        .alert_manager
        .get_recent_alerts(query.device_id.as_deref(), 50);

    let mut all_alerts = db_alerts;
    all_alerts.extend(recent_alerts);
    all_alerts.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    all_alerts.dedup_by(|a, b| a.timestamp == b.timestamp && a.alert_type == b.alert_type);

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
            let mut simulators = state.simulators.lock();
            if let Some(sim) = simulators.get_mut(&params.device_id) {
                sim.set_params(params.clone());
            }

            let mut analyzers = state.analyzers.lock();
            if let Some(analyzer) = analyzers.get_mut(&params.device_id) {
                analyzer.set_params(params.clone());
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
            DynamicsSimulator::new(params)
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

pub async fn analyze_efficiency(
    State(state): State<Arc<AppState>>,
    Json(req): Json<EfficiencyAnalysisRequest>,
) -> impl IntoResponse {
    let mut analyzers = state.analyzers.lock();
    let analyzer = analyzers
        .entry(req.device_id.clone())
        .or_insert_with(|| {
            let params = SimulationParams::default();
            CrushingAnalyzer::new(params)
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

    match state.db.insert_sensor_batch(&readings).await {
        Ok(_) => {
            for reading in &readings {
                process_alerts(&state, reading).await;
            }

            (
                StatusCode::OK,
                Json(ApiResponse::success(serde_json::json!({
                    "inserted": readings.len()
                }))),
            )
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::<()>::error(&format!("Batch insert failed: {}", e))),
        ),
    }
}
