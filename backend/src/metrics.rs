use metrics::{counter, describe_counter, describe_gauge, describe_histogram, gauge, histogram};
use once_cell::sync::Lazy;
use std::time::Instant;

pub static METRICS_INITIALIZED: Lazy<bool> = Lazy::new(|| {
    describe_counter!(
        "dtu_sensor_readings_total",
        "Total number of sensor readings received by DTU receiver"
    );
    describe_counter!(
        "dtu_sensor_readings_invalid_total",
        "Total number of invalid sensor readings rejected by validation"
    );
    describe_counter!(
        "dynamics_simulations_total",
        "Total number of dynamics simulations performed"
    );
    describe_counter!(
        "dynamics_impacts_total",
        "Total number of pestle impacts detected"
    );
    describe_counter!(
        "crushing_analyses_total",
        "Total number of crushing efficiency analyses performed"
    );
    describe_counter!(
        "crushing_particles_broken_total",
        "Total number of particles broken during crushing"
    );
    describe_counter!(
        "alerts_triggered_total",
        "Total number of alerts triggered",
        &["alert_type", "level"]
    );
    describe_counter!(
        "mqtt_messages_published_total",
        "Total number of MQTT messages published"
    );
    describe_counter!(
        "database_writes_total",
        "Total number of database writes",
        &["table"]
    );
    describe_counter!(
        "database_write_errors_total",
        "Total number of database write errors",
        &["table"]
    );
    describe_counter!(
        "http_requests_total",
        "Total number of HTTP requests",
        &["method", "path", "status"]
    );

    describe_gauge!(
        "dtu_active_devices",
        "Number of active devices sending data"
    );
    describe_gauge!(
        "dynamics_current_speed_rpm",
        "Current water wheel speed in RPM",
        &["device_id"]
    );
    describe_gauge!(
        "dynamics_pestle_position_meters",
        "Current pestle position in meters",
        &["device_id"]
    );
    describe_gauge!(
        "dynamics_pestle_velocity_mps",
        "Current pestle velocity in meters per second",
        &["device_id"]
    );
    describe_gauge!(
        "dynamics_spring_force_newtons",
        "Current buffer spring force in Newtons",
        &["device_id"]
    );
    describe_gauge!(
        "crushing_current_efficiency",
        "Current crushing efficiency ratio (0-1)",
        &["device_id"]
    );
    describe_gauge!(
        "crushing_average_particle_size_mm",
        "Current average particle size in mm",
        &["device_id"]
    );
    describe_gauge!(
        "crushing_reduction_ratio",
        "Current particle size reduction ratio",
        &["device_id"]
    );
    describe_gauge!(
        "mqtt_connection_status",
        "MQTT connection status (1=connected, 0=disconnected)"
    );
    describe_gauge!(
        "database_queue_size",
        "Current database write queue size"
    );
    describe_gauge!(
        "channel_buffer_usage_percent",
        "Channel buffer usage percentage",
        &["channel"]
    );

    describe_histogram!(
        "dynamics_calculation_duration_seconds",
        "Duration of dynamics simulation calculations in seconds"
    );
    describe_histogram!(
        "crushing_analysis_duration_seconds",
        "Duration of crushing efficiency analysis in seconds"
    );
    describe_histogram!(
        "database_write_duration_seconds",
        "Duration of database writes in seconds",
        &["table"]
    );
    describe_histogram!(
        "http_request_duration_seconds",
        "Duration of HTTP requests in seconds",
        &["method", "path"]
    );
    describe_histogram!(
        "sensor_processing_latency_seconds",
        "Latency from sensor reading receipt to database write in seconds"
    );

    true
});

pub fn init_metrics() {
    let _ = &*METRICS_INITIALIZED;
}

pub struct TimingGuard {
    start: Instant,
    metric_name: &'static str,
    labels: Vec<(&'static str, String)>,
}

impl TimingGuard {
    pub fn new(metric_name: &'static str) -> Self {
        Self {
            start: Instant::now(),
            metric_name,
            labels: Vec::new(),
        }
    }

    pub fn with_label(mut self, key: &'static str, value: impl Into<String>) -> Self {
        self.labels.push((key, value.into()));
        self
    }

    pub fn finish(self) {
        let duration = self.start.elapsed().as_secs_f64();
        if self.labels.is_empty() {
            histogram!(self.metric_name, duration);
        } else {
            let label_refs: Vec<(&str, &str)> = self
                .labels
                .iter()
                .map(|(k, v)| (*k, v.as_str()))
                .collect();
            histogram!(self.metric_name, duration, &label_refs);
        }
    }
}

impl Drop for TimingGuard {
    fn drop(&mut self) {
        let duration = self.start.elapsed().as_secs_f64();
        if self.labels.is_empty() {
            histogram!(self.metric_name, duration);
        } else {
            let label_refs: Vec<(&str, &str)> = self
                .labels
                .iter()
                .map(|(k, v)| (*k, v.as_str()))
                .collect();
            histogram!(self.metric_name, duration, &label_refs);
        }
    }
}

pub fn increment_sensor_reading() {
    counter!("dtu_sensor_readings_total", 1);
}

pub fn increment_invalid_sensor_reading() {
    counter!("dtu_sensor_readings_invalid_total", 1);
}

pub fn increment_simulation() {
    counter!("dynamics_simulations_total", 1);
}

pub fn increment_impact() {
    counter!("dynamics_impacts_total", 1);
}

pub fn increment_crushing_analysis() {
    counter!("crushing_analyses_total", 1);
}

pub fn increment_particles_broken(count: u64) {
    counter!("crushing_particles_broken_total", count);
}

pub fn increment_alert(alert_type: &str, level: &str) {
    counter!(
        "alerts_triggered_total",
        1,
        &[("alert_type", alert_type), ("level", level)]
    );
}

pub fn increment_mqtt_published() {
    counter!("mqtt_messages_published_total", 1);
}

pub fn increment_database_write(table: &str) {
    counter!("database_writes_total", 1, &[("table", table)]);
}

pub fn increment_database_write_error(table: &str) {
    counter!("database_write_errors_total", 1, &[("table", table)]);
}

pub fn increment_http_request(method: &str, path: &str, status: u16) {
    counter!(
        "http_requests_total",
        1,
        &[
            ("method", method),
            ("path", path),
            ("status", status.to_string())
        ]
    );
}

pub fn set_active_devices(count: f64) {
    gauge!("dtu_active_devices", count);
}

pub fn set_current_speed(device_id: &str, speed: f64) {
    gauge!("dynamics_current_speed_rpm", speed, &[("device_id", device_id)]);
}

pub fn set_pestle_position(device_id: &str, position: f64) {
    gauge!(
        "dynamics_pestle_position_meters",
        position,
        &[("device_id", device_id)]
    );
}

pub fn set_pestle_velocity(device_id: &str, velocity: f64) {
    gauge!(
        "dynamics_pestle_velocity_mps",
        velocity,
        &[("device_id", device_id)]
    );
}

pub fn set_spring_force(device_id: &str, force: f64) {
    gauge!(
        "dynamics_spring_force_newtons",
        force,
        &[("device_id", device_id)]
    );
}

pub fn set_crushing_efficiency(device_id: &str, efficiency: f64) {
    gauge!(
        "crushing_current_efficiency",
        efficiency,
        &[("device_id", device_id)]
    );
}

pub fn set_average_particle_size(device_id: &str, size: f64) {
    gauge!(
        "crushing_average_particle_size_mm",
        size,
        &[("device_id", device_id)]
    );
}

pub fn set_reduction_ratio(device_id: &str, ratio: f64) {
    gauge!(
        "crushing_reduction_ratio",
        ratio,
        &[("device_id", device_id)]
    );
}

pub fn set_mqtt_connected(connected: bool) {
    gauge!("mqtt_connection_status", if connected { 1.0 } else { 0.0 });
}

pub fn set_database_queue_size(size: f64) {
    gauge!("database_queue_size", size);
}

pub fn set_channel_buffer_usage(channel: &str, usage_percent: f64) {
    gauge!(
        "channel_buffer_usage_percent",
        usage_percent,
        &[("channel", channel)]
    );
}
