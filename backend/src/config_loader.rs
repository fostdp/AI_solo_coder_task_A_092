use config::{Config, ConfigError, File};
use once_cell::sync::Lazy;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Deserialize, Clone)]
pub struct DynamicsParams {
    pub gravity: f64,
    pub damping_coefficient: f64,
    pub restitution_coefficient: f64,
    pub cam_force_gain: f64,
    pub pestle_length: f64,
    pub buffer_spring: BufferSpringParams,
    pub pounding: PoundingParams,
    pub validation: ValidationParams,
}

#[derive(Debug, Deserialize, Clone)]
pub struct BufferSpringParams {
    pub stiffness: f64,
    pub preload: f64,
    pub max_compression: f64,
    pub nonlinear_factor: f64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct PoundingParams {
    pub impact_duration: f64,
    pub min_velocity_for_impact: f64,
    pub top_bounce_factor: f64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ValidationParams {
    pub min_speed_rpm: f64,
    pub max_speed_rpm: f64,
    pub min_force: f64,
    pub max_force: f64,
    pub min_displacement: f64,
    pub max_displacement: f64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ParticleParams {
    pub moisture: MoistureParams,
    pub particle_breakage: ParticleBreakageParams,
    pub efficiency: EfficiencyCalcParams,
}

#[derive(Debug, Deserialize, Clone)]
pub struct MoistureParams {
    pub optimal_content: f64,
    pub excess_decay_rate: f64,
    pub plasticizing_coefficient: f64,
    pub min_correction_factor: f64,
    pub min_moisture: f64,
    pub max_moisture: f64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ParticleBreakageParams {
    pub weibull_scale: f64,
    pub weibull_shape: f64,
    pub hardness_scale_factor: f64,
    pub initial_particle_count: usize,
    pub fragments_per_breakage: MinMaxRange,
    pub fragment_size_ratio: MinMaxRange,
    pub normal_std_factor: f64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct MinMaxRange {
    pub min: usize,
    pub max: usize,
}

#[derive(Debug, Deserialize, Clone)]
pub struct EfficiencyCalcParams {
    pub bond_work_index: f64,
    pub work_index_factor: f64,
    pub mass_density: f64,
    pub fine_particle_threshold: f64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct SystemConfig {
    pub channels: ChannelConfig,
    pub simulation: SimulationConfig,
    pub mqtt: MqttConfig,
    pub alert_thresholds: AlertThresholds,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ChannelConfig {
    pub dtu_to_simulator_buffer: usize,
    pub simulator_to_analyzer_buffer: usize,
    pub analyzer_to_alarm_buffer: usize,
    pub dtu_to_alarm_buffer: usize,
    pub simulator_to_db_buffer: usize,
}

#[derive(Debug, Deserialize, Clone)]
pub struct SimulationConfig {
    pub default_dt: f64,
    pub speed_timeout_seconds: f64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct MqttConfig {
    pub broker_url: String,
    pub client_id: String,
    pub qos: i32,
    pub topic_prefix: String,
    pub connection_timeout_seconds: u64,
    pub reconnect_interval_seconds: u64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct AlertThresholds {
    pub overspeed_rpm: f64,
    pub overheat_celsius: f64,
    pub abnormal_vibration: f64,
    pub low_efficiency: f64,
    pub overspeed_cooldown_seconds: u64,
    pub overheat_cooldown_seconds: u64,
    pub vibration_cooldown_seconds: u64,
    pub jam_cooldown_seconds: u64,
    pub low_efficiency_cooldown_seconds: u64,
}

fn get_config_dir() -> PathBuf {
    let mut path = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if !path.join("config").exists() {
        if path.ends_with("backend") {
            path = path.parent().unwrap_or(&path).to_path_buf();
        }
        path.push("backend");
    }
    path.push("config");
    path
}

pub fn load_dynamics_params() -> Result<DynamicsParams, ConfigError> {
    let config_dir = get_config_dir();
    let config = Config::builder()
        .add_source(File::from(config_dir.join("dynamics_params.json")))
        .build()?;
    config.try_deserialize()
}

pub fn load_particle_params() -> Result<ParticleParams, ConfigError> {
    let config_dir = get_config_dir();
    let config = Config::builder()
        .add_source(File::from(config_dir.join("particle_params.json")))
        .build()?;
    config.try_deserialize()
}

pub fn load_system_config() -> Result<SystemConfig, ConfigError> {
    let config_dir = get_config_dir();
    let config = Config::builder()
        .add_source(File::from(config_dir.join("system_config.json")))
        .build()?;
    config.try_deserialize()
}

pub static DYNAMICS_PARAMS: Lazy<DynamicsParams> = Lazy::new(|| {
    load_dynamics_params().expect("Failed to load dynamics parameters")
});

pub static PARTICLE_PARAMS: Lazy<ParticleParams> = Lazy::new(|| {
    load_particle_params().expect("Failed to load particle parameters")
});

pub static SYSTEM_CONFIG: Lazy<SystemConfig> = Lazy::new(|| {
    load_system_config().expect("Failed to load system configuration")
});
