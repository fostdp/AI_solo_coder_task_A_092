use crate::messages::{AlarmEvent, CrushingResult, DynamicsResult, ModuleMessage, ModuleReceiver};
use crate::database::ClickHouseClient;
use std::sync::Arc;
use tracing::{debug, error, info, warn};

pub struct DatabaseWriter {
    receiver: ModuleReceiver,
    db_client: Arc<ClickHouseClient>,
    write_buffer: Vec<DbWriteTask>,
    batch_size: usize,
}

#[derive(Debug, Clone)]
enum DbWriteTask {
    SensorData(crate::models::SensorReading),
    DynamicsResult(DynamicsResult),
    CrushingResult(CrushingResult),
    Alarm(AlarmEvent),
}

impl DatabaseWriter {
    pub fn new(receiver: ModuleReceiver, db_client: Arc<ClickHouseClient>) -> Self {
        Self {
            receiver,
            db_client,
            write_buffer: Vec::with_capacity(100),
            batch_size: 50,
        }
    }

    pub async fn run(mut self) {
        info!("Database Writer module started");

        loop {
            tokio::select! {
                Some(msg) = self.receiver.recv() => {
                    match msg {
                        ModuleMessage::SensorData(data) => {
                            self.write_buffer.push(DbWriteTask::SensorData(data.reading));
                        }
                        ModuleMessage::DynamicsResult(result) => {
                            self.write_buffer.push(DbWriteTask::DynamicsResult(result));
                        }
                        ModuleMessage::CrushingResult(result) => {
                            self.write_buffer.push(DbWriteTask::CrushingResult(result));
                        }
                        ModuleMessage::Alarm(alarm) => {
                            self.write_buffer.push(DbWriteTask::Alarm(alarm));
                        }
                        ModuleMessage::Shutdown => {
                            info!("Database Writer received shutdown signal, flushing buffer");
                            self.flush_buffer().await;
                            break;
                        }
                        _ => {
                            debug!("Database Writer received unexpected message type");
                        }
                    }

                    if self.write_buffer.len() >= self.batch_size {
                        self.flush_buffer().await;
                    }
                }
            }
        }

        info!("Database Writer module stopped");
    }

    async fn flush_buffer(&mut self) {
        if self.write_buffer.is_empty() {
            return;
        }

        let tasks: Vec<_> = self.write_buffer.drain(..).collect();
        let total = tasks.len();

        for task in tasks {
            self.execute_write(task).await;
        }

        debug!("Flushed {} database write tasks", total);
    }

    async fn execute_write(&self, task: DbWriteTask) {
        let result = match task {
            DbWriteTask::SensorData(reading) => {
                self.db_client.insert_sensor_reading(&reading).await
            }
            DbWriteTask::DynamicsResult(result) => {
                let sensor_reading = result.sensor_reading.clone();
                let insert1 = self.db_client.insert_sensor_reading(&sensor_reading).await;
                let metrics = crate::models::EfficiencyMetrics {
                    timestamp: result.timestamp,
                    device_id: result.device_id,
                    theoretical_energy: result.impact_energy.unwrap_or(0.0),
                    actual_energy: result.impact_energy.unwrap_or(0.0),
                    efficiency: if result.impact_energy.unwrap_or(0.0) > 0.0 {
                        0.5
                    } else {
                        0.0
                    },
                    reduction_ratio: 0.0,
                    average_particle_size: sensor_reading.grain_particle_size,
                    throughput: 0.0,
                    specific_energy: 0.0,
                    cumulative_impact_energy: 0.0,
                    total_impacts: if result.was_pounding { 1 } else { 0 },
                };
                let insert2 = self.db_client.insert_efficiency_metrics(&metrics).await;
                match (insert1, insert2) {
                    (Ok(_), Ok(_)) => Ok(()),
                    (Err(e), _) | (_, Err(e)) => Err(e),
                }
            }
            DbWriteTask::CrushingResult(result) => {
                self.db_client
                    .insert_efficiency_metrics(&result.metrics)
                    .await
            }
            DbWriteTask::Alarm(alarm) => {
                let alert = crate::models::Alert {
                    timestamp: *alarm.timestamp(),
                    device_id: alarm.device_id().to_string(),
                    alert_type: alarm.alert_type().to_string(),
                    level: match alarm {
                        AlarmEvent::Overspeed { level, .. }
                        | AlarmEvent::Overheat { level, .. }
                        | AlarmEvent::AbnormalVibration { level, .. }
                        | AlarmEvent::PestleJam { level, .. }
                        | AlarmEvent::LowEfficiency { level, .. } => level.to_string(),
                    },
                    message: self.format_alarm_message(&alarm),
                    acknowledged: false,
                    resolved: false,
                };
                self.db_client.insert_alert(&alert).await
            }
        };

        if let Err(e) = result {
            error!("Database write failed: {}", e);
        }
    }

    fn format_alarm_message(&self, alarm: &AlarmEvent) -> String {
        match alarm {
            AlarmEvent::Overspeed { speed, threshold, .. } => {
                format!("Water wheel overspeed: {:.1} RPM (threshold: {:.1} RPM)", speed, threshold)
            }
            AlarmEvent::Overheat { temperature, threshold, .. } => {
                format!("Overheat: {:.1}°C (threshold: {:.1}°C)", temperature, threshold)
            }
            AlarmEvent::AbnormalVibration { vibration, threshold, .. } => {
                format!(
                    "Abnormal vibration: {:.3} mm/s (threshold: {:.1} mm/s)",
                    vibration, threshold
                )
            }
            AlarmEvent::PestleJam { duration_seconds, .. } => {
                format!("Pestle jam detected, duration: {:.1}s", duration_seconds)
            }
            AlarmEvent::LowEfficiency { efficiency, threshold, .. } => {
                format!(
                    "Low crushing efficiency: {:.1}% (threshold: {:.1}%)",
                    efficiency * 100.0,
                    threshold * 100.0
                )
            }
        }
    }
}

pub async fn run_database_writer(
    receiver: ModuleReceiver,
    db_client: Arc<ClickHouseClient>,
) {
    let writer = DatabaseWriter::new(receiver, db_client);
    writer.run().await;
}
