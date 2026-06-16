use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorReading {
    pub timestamp: DateTime<Utc>,
    pub device_id: String,
    pub water_wheel_speed: f64,
    pub pestle_displacement: f64,
    pub pounding_force: f64,
    pub grain_particle_size: f64,
    pub temperature: f64,
    pub vibration: f64,
    pub moisture_content: f64,
}

impl SensorReading {
    pub fn new(device_id: String) -> Self {
        Self {
            timestamp: Utc::now(),
            device_id,
            water_wheel_speed: 0.0,
            pestle_displacement: 0.0,
            pounding_force: 0.0,
            grain_particle_size: 5.0,
            temperature: 25.0,
            vibration: 0.0,
            moisture_content: 0.12,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulationParams {
    pub device_id: String,
    pub cam_radius: f64,
    pub cam_eccentricity: f64,
    pub pestle_mass: f64,
    pub pestle_length: f64,
    pub grain_initial_size: f64,
    pub grain_hardness: f64,
    pub moisture_content: f64,
    pub buffer_spring_stiffness: f64,
    pub buffer_spring_preload: f64,
    pub buffer_spring_max_compression: f64,
    pub updated_at: DateTime<Utc>,
}

impl Default for SimulationParams {
    fn default() -> Self {
        Self {
            device_id: "default".to_string(),
            cam_radius: 0.3,
            cam_eccentricity: 0.15,
            pestle_mass: 25.0,
            pestle_length: 1.2,
            grain_initial_size: 5.0,
            grain_hardness: 0.8,
            moisture_content: 0.12,
            buffer_spring_stiffness: 8000.0,
            buffer_spring_preload: 0.02,
            buffer_spring_max_compression: 0.05,
            updated_at: Utc::now(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EfficiencyMetrics {
    pub timestamp: DateTime<Utc>,
    pub device_id: String,
    pub theoretical_energy: f64,
    pub actual_energy: f64,
    pub efficiency: f64,
    pub reduction_ratio: f64,
    pub average_particle_size: f64,
    pub throughput: f64,
    pub specific_energy: f64,
    pub cumulative_impact_energy: f64,
    pub total_impacts: u64,
}

impl EfficiencyMetrics {
    pub fn new(device_id: String) -> Self {
        Self {
            timestamp: Utc::now(),
            device_id,
            theoretical_energy: 0.0,
            actual_energy: 0.0,
            efficiency: 0.0,
            reduction_ratio: 0.0,
            average_particle_size: 5.0,
            throughput: 0.0,
            specific_energy: 0.0,
            cumulative_impact_energy: 0.0,
            total_impacts: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Alert {
    pub timestamp: DateTime<Utc>,
    pub device_id: String,
    pub alert_type: AlertType,
    pub severity: Severity,
    pub message: String,
    pub resolved: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AlertType {
    PestleJam,
    LowEfficiency,
    OverSpeed,
    HighTemperature,
    AbnormalVibration,
}

impl std::fmt::Display for AlertType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AlertType::PestleJam => write!(f, "pestle_jam"),
            AlertType::LowEfficiency => write!(f, "low_efficiency"),
            AlertType::OverSpeed => write!(f, "over_speed"),
            AlertType::HighTemperature => write!(f, "high_temperature"),
            AlertType::AbnormalVibration => write!(f, "abnormal_vibration"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Critical,
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Severity::Info => write!(f, "info"),
            Severity::Warning => write!(f, "warning"),
            Severity::Critical => write!(f, "critical"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulationState {
    pub device_id: String,
    pub time: f64,
    pub phase: f64,
    pub pestle_position: f64,
    pub pestle_velocity: f64,
    pub cam_angle: f64,
    pub is_pounding: bool,
    pub impact_energy: f64,
    pub current_particle_size: f64,
}

impl SimulationState {
    pub fn new(device_id: String, initial_particle_size: f64) -> Self {
        Self {
            device_id,
            time: 0.0,
            phase: 0.0,
            pestle_position: 0.0,
            pestle_velocity: 0.0,
            cam_angle: 0.0,
            is_pounding: false,
            impact_energy: 0.0,
            current_particle_size: initial_particle_size,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiResponse<T> {
    pub success: bool,
    pub data: Option<T>,
    pub message: String,
    pub request_id: String,
}

impl<T> ApiResponse<T> {
    pub fn success(data: T) -> Self {
        Self {
            success: true,
            data: Some(data),
            message: "OK".to_string(),
            request_id: Uuid::new_v4().to_string(),
        }
    }

    pub fn error(message: &str) -> Self {
        Self {
            success: false,
            data: None,
            message: message.to_string(),
            request_id: Uuid::new_v4().to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryParams {
    pub device_id: Option<String>,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EfficiencyAnalysisRequest {
    pub device_id: String,
    pub wheel_speed_range: (f64, f64),
    pub pestle_mass_range: (f64, f64),
    pub steps: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EfficiencyAnalysisResult {
    pub device_id: String,
    pub optimal_speed: f64,
    pub optimal_mass: f64,
    pub max_efficiency: f64,
    pub efficiency_matrix: Vec<Vec<f64>>,
    pub speed_values: Vec<f64>,
    pub mass_values: Vec<f64>,
}
