use crate::config_loader::{DYNAMICS_PARAMS, SYSTEM_CONFIG};
use crate::messages::{ModuleMessage, ModuleSender, ValidatedSensorData};
use crate::models::SensorReading;
use chrono::Utc;
use std::collections::HashMap;
use tracing::{debug, error, info, warn};

pub struct DtuReceiver {
    simulator_sender: ModuleSender,
    alarm_sender: ModuleSender,
    device_last_seen: HashMap<String, chrono::DateTime<Utc>>,
}

impl DtuReceiver {
    pub fn new(simulator_sender: ModuleSender, alarm_sender: ModuleSender) -> Self {
        Self {
            simulator_sender,
            alarm_sender,
            device_last_seen: HashMap::new(),
        }
    }

    pub async fn process_single_reading(
        &mut self,
        reading: SensorReading,
    ) -> Result<ValidatedSensorData, Vec<String>> {
        let validation = self.validate_sensor_data(&reading);

        if !validation.errors.is_empty() {
            warn!(
                "Sensor data validation failed for {}: {:?}",
                reading.device_id, validation.errors
            );
            return Err(validation.errors);
        }

        let validated = ValidatedSensorData {
            reading: reading.clone(),
            received_at: Utc::now(),
            validation_errors: vec![],
        };

        self.device_last_seen
            .insert(reading.device_id.clone(), Utc::now());

        self.dispatch_to_modules(validated.clone()).await;

        Ok(validated)
    }

    pub async fn process_batch_readings(
        &mut self,
        readings: Vec<SensorReading>,
    ) -> (Vec<ValidatedSensorData>, Vec<(usize, Vec<String>)>) {
        let mut success = Vec::with_capacity(readings.len());
        let mut failures = Vec::new();

        for (idx, reading) in readings.into_iter().enumerate() {
            match self.process_single_reading(reading).await {
                Ok(validated) => success.push(validated),
                Err(errors) => failures.push((idx, errors)),
            }
        }

        if !failures.is_empty() {
            warn!(
                "Batch processing completed with {} failures out of {}",
                failures.len(),
                success.len() + failures.len()
            );
        }

        (success, failures)
    }

    fn validate_sensor_data(&self, reading: &SensorReading) -> ValidationResult {
        let mut errors = Vec::new();
        let v = &DYNAMICS_PARAMS.validation;

        if reading.device_id.trim().is_empty() {
            errors.push("device_id cannot be empty".to_string());
        }

        if reading.water_wheel_speed < v.min_speed_rpm || reading.water_wheel_speed > v.max_speed_rpm
        {
            errors.push(format!(
                "water_wheel_speed {} out of range [{:.2}, {:.2}]",
                reading.water_wheel_speed, v.min_speed_rpm, v.max_speed_rpm
            ));
        }

        if reading.pounding_force < v.min_force || reading.pounding_force > v.max_force {
            errors.push(format!(
                "pounding_force {} out of range [{:.2}, {:.2}]",
                reading.pounding_force, v.min_force, v.max_force
            ));
        }

        if reading.pestle_displacement < v.min_displacement
            || reading.pestle_displacement > v.max_displacement
        {
            errors.push(format!(
                "pestle_displacement {} out of range [{:.4}, {:.4}]",
                reading.pestle_displacement, v.min_displacement, v.max_displacement
            ));
        }

        if reading.grain_particle_size <= 0.0 {
            errors.push(format!(
                "grain_particle_size {} must be positive",
                reading.grain_particle_size
            ));
        }

        if reading.temperature < -40.0 || reading.temperature > 150.0 {
            errors.push(format!(
                "temperature {} out of reasonable range [-40, 150]",
                reading.temperature
            ));
        }

        if reading.vibration < 0.0 {
            errors.push(format!(
                "vibration {} cannot be negative",
                reading.vibration
            ));
        }

        if reading.moisture_content < 0.0 || reading.moisture_content > 1.0 {
            errors.push(format!(
                "moisture_content {} out of range [0, 1]",
                reading.moisture_content
            ));
        }

        ValidationResult {
            is_valid: errors.is_empty(),
            errors,
        }
    }

    async fn dispatch_to_modules(&self, data: ValidatedSensorData) {
        let msg_for_sim = ModuleMessage::SensorData(data.clone());
        let msg_for_alarm = ModuleMessage::SensorData(data.clone());

        if let Err(e) = self.simulator_sender.send(msg_for_sim).await {
            error!("Failed to send sensor data to dynamics simulator: {}", e);
        }

        if let Err(e) = self.alarm_sender.send(msg_for_alarm).await {
            error!("Failed to send sensor data to alarm module: {}", e);
        }

        debug!(
            "Dispatched sensor data from {} to modules",
            data.reading.device_id
        );
    }

    pub async fn broadcast_params_update(&self, params: crate::models::SimulationParams) {
        let msg = ModuleMessage::UpdateParams(params.clone());

        if let Err(e) = self.simulator_sender.send(msg.clone()).await {
            error!("Failed to send params update to simulator: {}", e);
        }
        if let Err(e) = self.alarm_sender.send(msg).await {
            error!("Failed to send params update to alarm: {}", e);
        }

        info!("Broadcast parameter update for device: {}", params.device_id);
    }

    pub async fn broadcast_reset(&self, device_id: String) {
        let msg = ModuleMessage::Reset(device_id.clone());

        if let Err(e) = self.simulator_sender.send(msg.clone()).await {
            error!("Failed to send reset to simulator: {}", e);
        }
        if let Err(e) = self.alarm_sender.send(msg).await {
            error!("Failed to send reset to alarm: {}", e);
        }

        info!("Broadcast reset for device: {}", device_id);
    }

    pub async fn shutdown(&self) {
        let _ = self.simulator_sender.send(ModuleMessage::Shutdown).await;
        let _ = self.alarm_sender.send(ModuleMessage::Shutdown).await;
        info!("DtuReceiver shutdown broadcast complete");
    }
}

struct ValidationResult {
    is_valid: bool,
    errors: Vec<String>,
}

pub async fn run_dtu_receiver(
    mut receiver: super::ModuleReceiver,
    simulator_sender: ModuleSender,
    alarm_sender: ModuleSender,
) {
    info!("DTU Receiver module started");

    let mut dtu = DtuReceiver::new(simulator_sender, alarm_sender);

    while let Some(msg) = receiver.recv().await {
        match msg {
            ModuleMessage::Shutdown => {
                info!("DTU Receiver received shutdown signal");
                dtu.shutdown().await;
                break;
            }
            _ => {
                debug!("DTU Receiver received unexpected message type");
            }
        }
    }

    info!("DTU Receiver module stopped");
}
