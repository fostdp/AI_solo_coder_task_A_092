use chrono::{DateTime, Utc};
use std::sync::Arc;
use thiserror::Error;
use tracing::{debug, error, info};

use crate::models::{Alert, AlertType, EfficiencyMetrics, QueryParams, SensorReading, Severity, SimulationParams};

#[derive(Debug, Error)]
pub enum DatabaseError {
    #[error("ClickHouse error: {0}")]
    ClickHouseError(String),
    #[error("Connection error: {0}")]
    ConnectionError(String),
    #[error("Query error: {0}")]
    QueryError(String),
}

pub struct ClickHouseClient {
    client: Arc<clickhouse::Client>,
}

impl ClickHouseClient {
    pub fn new(url: &str, database: &str) -> Result<Self, DatabaseError> {
        let client = clickhouse::Client::default()
            .with_url(url)
            .with_database(database);

        Ok(Self {
            client: Arc::new(client),
        })
    }

    pub async fn insert_sensor_reading(&self, reading: &SensorReading) -> Result<(), DatabaseError> {
        let mut insert = self
            .client
            .insert("sensor_data")
            .map_err(|e| DatabaseError::QueryError(e.to_string()))?;

        insert
            .write(ClickHouseSensorRow::from_reading(reading))
            .map_err(|e| DatabaseError::ClickHouseError(e.to_string()))?;

        insert
            .commit()
            .await
            .map_err(|e| DatabaseError::ClickHouseError(e.to_string()))?;

        debug!("Inserted sensor reading for device: {}", reading.device_id);
        Ok(())
    }

    pub async fn insert_sensor_batch(&self, readings: &[SensorReading]) -> Result<(), DatabaseError> {
        if readings.is_empty() {
            return Ok(());
        }

        let mut insert = self
            .client
            .insert("sensor_data")
            .map_err(|e| DatabaseError::QueryError(e.to_string()))?;

        for reading in readings {
            insert
                .write(ClickHouseSensorRow::from_reading(reading))
                .map_err(|e| DatabaseError::ClickHouseError(e.to_string()))?;
        }

        insert
            .commit()
            .await
            .map_err(|e| DatabaseError::ClickHouseError(e.to_string()))?;

        debug!("Inserted {} sensor readings", readings.len());
        Ok(())
    }

    pub async fn query_sensor_data(&self, params: &QueryParams) -> Result<Vec<SensorReading>, DatabaseError> {
        let mut query = String::from(
            "SELECT timestamp, device_id, water_wheel_speed, pestle_displacement, pounding_force, grain_particle_size, temperature, vibration FROM sensor_data WHERE 1=1"
        );

        let mut conditions: Vec<String> = Vec::new();

        if let Some(device_id) = &params.device_id {
            conditions.push(format!("device_id = '{}'", device_id));
        }

        if let Some(start_time) = params.start_time {
            conditions.push(format!(
                "timestamp >= '{}'",
                start_time.format("%Y-%m-%d %H:%M:%S%.3f")
            ));
        }

        if let Some(end_time) = params.end_time {
            conditions.push(format!(
                "timestamp <= '{}'",
                end_time.format("%Y-%m-%d %H:%M:%S%.3f")
            ));
        }

        if !conditions.is_empty() {
            query.push_str(" AND ");
            query.push_str(&conditions.join(" AND "));
        }

        query.push_str(" ORDER BY timestamp DESC");

        if let Some(limit) = params.limit {
            query.push_str(&format!(" LIMIT {}", limit));
        }

        let rows: Vec<ClickHouseSensorRow> = self
            .client
            .query(&query)
            .fetch_all()
            .await
            .map_err(|e| DatabaseError::QueryError(e.to_string()))?;

        Ok(rows.into_iter().map(|row| row.to_reading()).collect())
    }

    pub async fn insert_efficiency_metrics(&self, metrics: &EfficiencyMetrics) -> Result<(), DatabaseError> {
        let mut insert = self
            .client
            .insert("efficiency_metrics")
            .map_err(|e| DatabaseError::QueryError(e.to_string()))?;

        insert
            .write(ClickHouseEfficiencyRow::from_metrics(metrics))
            .map_err(|e| DatabaseError::ClickHouseError(e.to_string()))?;

        insert
            .commit()
            .await
            .map_err(|e| DatabaseError::ClickHouseError(e.to_string()))?;

        debug!("Inserted efficiency metrics for device: {}", metrics.device_id);
        Ok(())
    }

    pub async fn query_efficiency_metrics(&self, params: &QueryParams) -> Result<Vec<EfficiencyMetrics>, DatabaseError> {
        let mut query = String::from(
            "SELECT timestamp, device_id, crushing_efficiency, energy_consumption, throughput, particle_size_reduction_ratio, cumulative_impacts FROM efficiency_metrics WHERE 1=1"
        );

        let mut conditions: Vec<String> = Vec::new();

        if let Some(device_id) = &params.device_id {
            conditions.push(format!("device_id = '{}'", device_id));
        }

        if let Some(start_time) = params.start_time {
            conditions.push(format!(
                "timestamp >= '{}'",
                start_time.format("%Y-%m-%d %H:%M:%S%.3f")
            ));
        }

        if let Some(end_time) = params.end_time {
            conditions.push(format!(
                "timestamp <= '{}'",
                end_time.format("%Y-%m-%d %H:%M:%S%.3f")
            ));
        }

        if !conditions.is_empty() {
            query.push_str(" AND ");
            query.push_str(&conditions.join(" AND "));
        }

        query.push_str(" ORDER BY timestamp DESC");

        if let Some(limit) = params.limit {
            query.push_str(&format!(" LIMIT {}", limit));
        }

        let rows: Vec<ClickHouseEfficiencyRow> = self
            .client
            .query(&query)
            .fetch_all()
            .await
            .map_err(|e| DatabaseError::QueryError(e.to_string()))?;

        Ok(rows.into_iter().map(|row| row.to_metrics()).collect())
    }

    pub async fn insert_alert(&self, alert: &Alert) -> Result<(), DatabaseError> {
        let mut insert = self
            .client
            .insert("alerts")
            .map_err(|e| DatabaseError::QueryError(e.to_string()))?;

        insert
            .write(ClickHouseAlertRow::from_alert(alert))
            .map_err(|e| DatabaseError::ClickHouseError(e.to_string()))?;

        insert
            .commit()
            .await
            .map_err(|e| DatabaseError::ClickHouseError(e.to_string()))?;

        info!(
            "Inserted alert: {} for device: {}",
            alert.alert_type, alert.device_id
        );
        Ok(())
    }

    pub async fn query_alerts(&self, params: &QueryParams) -> Result<Vec<Alert>, DatabaseError> {
        let mut query = String::from(
            "SELECT timestamp, device_id, alert_type, severity, message, resolved FROM alerts WHERE 1=1"
        );

        let mut conditions: Vec<String> = Vec::new();

        if let Some(device_id) = &params.device_id {
            conditions.push(format!("device_id = '{}'", device_id));
        }

        if let Some(start_time) = params.start_time {
            conditions.push(format!(
                "timestamp >= '{}'",
                start_time.format("%Y-%m-%d %H:%M:%S%.3f")
            ));
        }

        if let Some(end_time) = params.end_time {
            conditions.push(format!(
                "timestamp <= '{}'",
                end_time.format("%Y-%m-%d %H:%M:%S%.3f")
            ));
        }

        if !conditions.is_empty() {
            query.push_str(" AND ");
            query.push_str(&conditions.join(" AND "));
        }

        query.push_str(" ORDER BY timestamp DESC");

        if let Some(limit) = params.limit {
            query.push_str(&format!(" LIMIT {}", limit));
        }

        let rows: Vec<ClickHouseAlertRow> = self
            .client
            .query(&query)
            .fetch_all()
            .await
            .map_err(|e| DatabaseError::QueryError(e.to_string()))?;

        Ok(rows.into_iter().map(|row| row.to_alert()).collect())
    }

    pub async fn get_simulation_params(&self, device_id: &str) -> Result<Option<SimulationParams>, DatabaseError> {
        let query = format!(
            "SELECT device_id, cam_radius, cam_eccentricity, pestle_mass, pestle_length, grain_initial_size, grain_hardness, updated_at FROM simulation_params WHERE device_id = '{}' LIMIT 1",
            device_id
        );

        let rows: Vec<ClickHouseParamsRow> = self
            .client
            .query(&query)
            .fetch_all()
            .await
            .map_err(|e| DatabaseError::QueryError(e.to_string()))?;

        Ok(rows.into_iter().next().map(|row| row.to_params()))
    }

    pub async fn upsert_simulation_params(&self, params: &SimulationParams) -> Result<(), DatabaseError> {
        let query = format!(
            "ALTER TABLE simulation_params UPDATE \
            cam_radius = {}, cam_eccentricity = {}, pestle_mass = {}, \
            pestle_length = {}, grain_initial_size = {}, grain_hardness = {}, \
            moisture_content = {}, buffer_spring_stiffness = {}, buffer_spring_preload = {}, buffer_spring_max_compression = {}, \
            updated_at = now64() \
            WHERE device_id = '{}'",
            params.cam_radius,
            params.cam_eccentricity,
            params.pestle_mass,
            params.pestle_length,
            params.grain_initial_size,
            params.grain_hardness,
            params.moisture_content,
            params.buffer_spring_stiffness,
            params.buffer_spring_preload,
            params.buffer_spring_max_compression,
            params.device_id
        );

        match self
            .client
            .query(&query)
            .execute()
            .await
        {
            Ok(_) => {}
            Err(e) => {
                error!("Failed to update params: {}", e);
                return Err(DatabaseError::QueryError(e.to_string()));
            }
        }

        let existing = self.get_simulation_params(&params.device_id).await?;
        if existing.is_none() {
            let insert_query = format!(
                "INSERT INTO simulation_params (device_id, cam_radius, cam_eccentricity, pestle_mass, pestle_length, grain_initial_size, grain_hardness, moisture_content, buffer_spring_stiffness, buffer_spring_preload, buffer_spring_max_compression, updated_at) VALUES ('{}', {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, now64())",
                params.device_id,
                params.cam_radius,
                params.cam_eccentricity,
                params.pestle_mass,
                params.pestle_length,
                params.grain_initial_size,
                params.grain_hardness,
                params.moisture_content,
                params.buffer_spring_stiffness,
                params.buffer_spring_preload,
                params.buffer_spring_max_compression
            );

            self.client
                .query(&insert_query)
                .execute()
                .await
                .map_err(|e| DatabaseError::QueryError(e.to_string()))?;
        }

        Ok(())
    }

    pub async fn get_latest_sensor_reading(&self, device_id: &str) -> Result<Option<SensorReading>, DatabaseError> {
        let query = format!(
            "SELECT timestamp, device_id, water_wheel_speed, pestle_displacement, pounding_force, grain_particle_size, temperature, vibration FROM sensor_data WHERE device_id = '{}' ORDER BY timestamp DESC LIMIT 1",
            device_id
        );

        let rows: Vec<ClickHouseSensorRow> = self
            .client
            .query(&query)
            .fetch_all()
            .await
            .map_err(|e| DatabaseError::QueryError(e.to_string()))?;

        Ok(rows.into_iter().next().map(|row| row.to_reading()))
    }

    pub async fn get_aggregated_data(
        &self,
        device_id: &str,
        hours: u32,
    ) -> Result<Vec<SensorReading>, DatabaseError> {
        let query = format!(
            "SELECT timestamp, device_id, water_wheel_speed, pestle_displacement, pounding_force, grain_particle_size, temperature, vibration \
             FROM sensor_data_1h_mv FINAL \
             WHERE device_id = '{}' AND time_bucket >= now() - INTERVAL {} HOUR \
             ORDER BY time_bucket DESC",
            device_id, hours
        );

        let rows: Vec<ClickHouseSensorRow> = self
            .client
            .query(&query)
            .fetch_all()
            .await
            .map_err(|e| DatabaseError::QueryError(e.to_string()))?;

        Ok(rows.into_iter().map(|row| row.to_reading()).collect())
    }
}

#[derive(Debug, clickhouse::Row, serde::Deserialize, serde::Serialize)]
struct ClickHouseSensorRow {
    timestamp: DateTime<Utc>,
    device_id: String,
    water_wheel_speed: f64,
    pestle_displacement: f64,
    pounding_force: f64,
    grain_particle_size: f64,
    temperature: f64,
    vibration: f64,
    moisture_content: f64,
}

impl ClickHouseSensorRow {
    fn from_reading(reading: &SensorReading) -> Self {
        Self {
            timestamp: reading.timestamp,
            device_id: reading.device_id.clone(),
            water_wheel_speed: reading.water_wheel_speed,
            pestle_displacement: reading.pestle_displacement,
            pounding_force: reading.pounding_force,
            grain_particle_size: reading.grain_particle_size,
            temperature: reading.temperature,
            vibration: reading.vibration,
            moisture_content: reading.moisture_content,
        }
    }

    fn to_reading(self) -> SensorReading {
        SensorReading {
            timestamp: self.timestamp,
            device_id: self.device_id,
            water_wheel_speed: self.water_wheel_speed,
            pestle_displacement: self.pestle_displacement,
            pounding_force: self.pounding_force,
            grain_particle_size: self.grain_particle_size,
            temperature: self.temperature,
            vibration: self.vibration,
            moisture_content: self.moisture_content,
        }
    }
}

#[derive(Debug, clickhouse::Row, serde::Deserialize, serde::Serialize)]
struct ClickHouseEfficiencyRow {
    timestamp: DateTime<Utc>,
    device_id: String,
    theoretical_energy: f64,
    actual_energy: f64,
    efficiency: f64,
    reduction_ratio: f64,
    average_particle_size: f64,
    throughput: f64,
    specific_energy: f64,
    cumulative_impact_energy: f64,
    total_impacts: u64,
}

impl ClickHouseEfficiencyRow {
    fn from_metrics(metrics: &EfficiencyMetrics) -> Self {
        Self {
            timestamp: metrics.timestamp,
            device_id: metrics.device_id.clone(),
            theoretical_energy: metrics.theoretical_energy,
            actual_energy: metrics.actual_energy,
            efficiency: metrics.efficiency,
            reduction_ratio: metrics.reduction_ratio,
            average_particle_size: metrics.average_particle_size,
            throughput: metrics.throughput,
            specific_energy: metrics.specific_energy,
            cumulative_impact_energy: metrics.cumulative_impact_energy,
            total_impacts: metrics.total_impacts,
        }
    }

    fn to_metrics(self) -> EfficiencyMetrics {
        EfficiencyMetrics {
            timestamp: self.timestamp,
            device_id: self.device_id,
            theoretical_energy: self.theoretical_energy,
            actual_energy: self.actual_energy,
            efficiency: self.efficiency,
            reduction_ratio: self.reduction_ratio,
            average_particle_size: self.average_particle_size,
            throughput: self.throughput,
            specific_energy: self.specific_energy,
            cumulative_impact_energy: self.cumulative_impact_energy,
            total_impacts: self.total_impacts,
        }
    }
}

#[derive(Debug, clickhouse::Row, serde::Deserialize, serde::Serialize)]
struct ClickHouseAlertRow {
    timestamp: DateTime<Utc>,
    device_id: String,
    alert_type: String,
    severity: String,
    message: String,
    resolved: u8,
}

impl ClickHouseAlertRow {
    fn from_alert(alert: &Alert) -> Self {
        Self {
            timestamp: alert.timestamp,
            device_id: alert.device_id.clone(),
            alert_type: alert.alert_type.to_string(),
            severity: alert.severity.to_string(),
            message: alert.message.clone(),
            resolved: if alert.resolved { 1 } else { 0 },
        }
    }

    fn to_alert(self) -> Alert {
        let alert_type = match self.alert_type.as_str() {
            "pestle_jam" => AlertType::PestleJam,
            "low_efficiency" => AlertType::LowEfficiency,
            "over_speed" => AlertType::OverSpeed,
            "high_temperature" => AlertType::HighTemperature,
            "abnormal_vibration" => AlertType::AbnormalVibration,
            _ => AlertType::LowEfficiency,
        };

        let severity = match self.severity.as_str() {
            "info" => Severity::Info,
            "warning" => Severity::Warning,
            "critical" => Severity::Critical,
            _ => Severity::Warning,
        };

        Alert {
            timestamp: self.timestamp,
            device_id: self.device_id,
            alert_type,
            severity,
            message: self.message,
            resolved: self.resolved != 0,
        }
    }
}

#[derive(Debug, clickhouse::Row, serde::Deserialize, serde::Serialize)]
struct ClickHouseParamsRow {
    device_id: String,
    cam_radius: f64,
    cam_eccentricity: f64,
    pestle_mass: f64,
    pestle_length: f64,
    grain_initial_size: f64,
    grain_hardness: f64,
    moisture_content: f64,
    buffer_spring_stiffness: f64,
    buffer_spring_preload: f64,
    buffer_spring_max_compression: f64,
    updated_at: DateTime<Utc>,
}

impl ClickHouseParamsRow {
    fn to_params(self) -> SimulationParams {
        SimulationParams {
            device_id: self.device_id,
            cam_radius: self.cam_radius,
            cam_eccentricity: self.cam_eccentricity,
            pestle_mass: self.pestle_mass,
            pestle_length: self.pestle_length,
            grain_initial_size: self.grain_initial_size,
            grain_hardness: self.grain_hardness,
            moisture_content: self.moisture_content,
            buffer_spring_stiffness: self.buffer_spring_stiffness,
            buffer_spring_preload: self.buffer_spring_preload,
            buffer_spring_max_compression: self.buffer_spring_max_compression,
            updated_at: self.updated_at,
        }
    }
}
