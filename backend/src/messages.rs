use crate::models::{SensorReading, EfficiencyMetrics, SimulationParams};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidatedSensorData {
    pub reading: SensorReading,
    pub received_at: DateTime<Utc>,
    pub validation_errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DynamicsResult {
    pub device_id: String,
    pub timestamp: DateTime<Utc>,
    pub cam_angle: f64,
    pub cam_displacement: f64,
    pub pestle_position: f64,
    pub pestle_velocity: f64,
    pub impact_energy: Option<f64>,
    pub pounding_force: f64,
    pub was_pounding: bool,
    pub spring_force: f64,
    pub sensor_reading: SensorReading,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrushingResult {
    pub device_id: String,
    pub timestamp: DateTime<Utc>,
    pub impact_energy: f64,
    pub broken_count: usize,
    pub new_particle_count: usize,
    pub average_size: f64,
    pub reduction_ratio: f64,
    pub efficiency: f64,
    pub metrics: EfficiencyMetrics,
    pub dynamics_result: DynamicsResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AlarmEvent {
    Overspeed {
        device_id: String,
        timestamp: DateTime<Utc>,
        speed: f64,
        threshold: f64,
        level: AlarmLevel,
    },
    Overheat {
        device_id: String,
        timestamp: DateTime<Utc>,
        temperature: f64,
        threshold: f64,
        level: AlarmLevel,
    },
    AbnormalVibration {
        device_id: String,
        timestamp: DateTime<Utc>,
        vibration: f64,
        threshold: f64,
        level: AlarmLevel,
    },
    PestleJam {
        device_id: String,
        timestamp: DateTime<Utc>,
        duration_seconds: f64,
        level: AlarmLevel,
    },
    LowEfficiency {
        device_id: String,
        timestamp: DateTime<Utc>,
        efficiency: f64,
        threshold: f64,
        level: AlarmLevel,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum AlarmLevel {
    Info,
    Warning,
    Critical,
}

impl std::fmt::Display for AlarmLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AlarmLevel::Info => write!(f, "INFO"),
            AlarmLevel::Warning => write!(f, "WARNING"),
            AlarmLevel::Critical => write!(f, "CRITICAL"),
        }
    }
}

#[derive(Debug, Clone)]
pub enum ModuleMessage {
    SensorData(ValidatedSensorData),
    DynamicsResult(DynamicsResult),
    CrushingResult(CrushingResult),
    Alarm(AlarmEvent),
    UpdateParams(SimulationParams),
    Reset(String),
    Shutdown,
}

pub type ModuleSender = tokio::sync::mpsc::Sender<ModuleMessage>;
pub type ModuleReceiver = tokio::sync::mpsc::Receiver<ModuleMessage>;
