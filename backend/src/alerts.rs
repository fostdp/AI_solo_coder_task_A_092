use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use parking_lot::Mutex;
use rumqttc::{AsyncClient, LastWill, MqttOptions, QoS};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::time::sleep;
use tracing::{debug, error, info, warn};

use crate::models::{Alert, AlertType, Severity};

#[derive(Debug, Error)]
pub enum AlertError {
    #[error("MQTT connection error: {0}")]
    MqttConnectionError(String),
    #[error("MQTT publish error: {0}")]
    MqttPublishError(String),
    #[error("Alert configuration error: {0}")]
    ConfigError(String),
}

pub struct AlertConfig {
    pub broker_host: String,
    pub broker_port: u16,
    pub client_id: String,
    pub topic_prefix: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub jam_threshold_seconds: f64,
    pub low_efficiency_threshold: f64,
    pub over_speed_threshold: f64,
    pub high_temp_threshold: f64,
    pub abnormal_vibration_threshold: f64,
}

impl Default for AlertConfig {
    fn default() -> Self {
        Self {
            broker_host: "localhost".to_string(),
            broker_port: 1883,
            client_id: "watermill-alert-service".to_string(),
            topic_prefix: "watermill/alerts".to_string(),
            username: None,
            password: None,
            jam_threshold_seconds: 3.0,
            low_efficiency_threshold: 0.3,
            over_speed_threshold: 60.0,
            high_temp_threshold: 60.0,
            abnormal_vibration_threshold: 5.0,
        }
    }
}

pub struct AlertManager {
    client: Option<AsyncClient>,
    config: AlertConfig,
    recent_alerts: Arc<Mutex<Vec<AlertRecord>>>,
    device_states: Arc<Mutex<std::collections::HashMap<String, DeviceAlertState>>>,
    connected: Arc<Mutex<bool>>,
}

#[derive(Debug, Clone)]
struct AlertRecord {
    alert: Alert,
    cooldown_until: chrono::DateTime<Utc>,
}

#[derive(Debug, Clone)]
struct DeviceAlertState {
    device_id: String,
    last_jam_time: Option<chrono::DateTime<Utc>>,
    jam_start_time: Option<chrono::DateTime<Utc>>,
    consecutive_low_efficiency: u32,
    last_alert_times: std::collections::HashMap<AlertType, chrono::DateTime<Utc>>,
}

impl DeviceAlertState {
    fn new(device_id: String) -> Self {
        Self {
            device_id,
            last_jam_time: None,
            jam_start_time: None,
            consecutive_low_efficiency: 0,
            last_alert_times: std::collections::HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertMessage {
    pub timestamp: String,
    pub device_id: String,
    pub alert_type: String,
    pub severity: String,
    pub message: String,
    pub value: f64,
    pub threshold: f64,
}

impl AlertManager {
    pub fn new(config: AlertConfig) -> Result<Self, AlertError> {
        Ok(Self {
            client: None,
            config,
            recent_alerts: Arc::new(Mutex::new(Vec::new())),
            device_states: Arc::new(Mutex::new(std::collections::HashMap::new())),
            connected: Arc::new(Mutex::false()),
        })
    }

    pub async fn connect(&mut self) -> Result<(), AlertError> {
        let mut mqtt_options = MqttOptions::new(
            &self.config.client_id,
            &self.config.broker_host,
            self.config.broker_port,
        );

        mqtt_options.set_keep_alive(Duration::from_secs(30));

        if let Some(username) = &self.config.username {
            mqtt_options.set_credentials(username, self.config.password.clone().unwrap_or_default());
        }

        let last_will = LastWill::new(
            format!("{}/status", self.config.topic_prefix),
            "offline",
            QoS::AtLeastOnce,
            true,
        );
        mqtt_options.set_last_will(last_will);

        let (client, mut eventloop) = AsyncClient::new(mqtt_options, 10);
        self.client = Some(client.clone());

        let connected = self.connected.clone();

        tokio::spawn(async move {
            loop {
                match eventloop.poll().await {
                    Ok(notification) => {
                        debug!("MQTT notification: {:?}", notification);
                        if let rumqttc::Event::Incoming(packet) = &notification {
                            if matches!(packet, rumqttc::Packet::ConnAck(_)) {
                                let mut conn = connected.lock();
                                *conn = true;
                                info!("MQTT connected successfully");
                            }
                        }
                    }
                    Err(e) => {
                        error!("MQTT eventloop error: {}", e);
                        let mut conn = connected.lock();
                        *conn = false;
                        sleep(Duration::from_secs(5)).await;
                    }
                }
            }
        });

        sleep(Duration::from_millis(500)).await;

        if let Some(c) = &self.client {
            match c
                .publish(
                    format!("{}/status", self.config.topic_prefix),
                    QoS::AtLeastOnce,
                    true,
                    "online",
                )
                .await
            {
                Ok(_) => info!("Published online status"),
                Err(e) => warn!("Failed to publish status: {}", e),
            }
        }

        Ok(())
    }

    pub fn is_connected(&self) -> bool {
        *self.connected.lock()
    }

    pub async fn check_and_alert_jam(
        &self,
        device_id: &str,
        is_jammed: bool,
        displacement: f64,
    ) -> Option<Alert> {
        let now = Utc::now();
        let mut states = self.device_states.lock();
        let state = states
            .entry(device_id.to_string())
            .or_insert_with(|| DeviceAlertState::new(device_id.to_string()));

        if is_jammed {
            if state.jam_start_time.is_none() {
                state.jam_start_time = Some(now);
                return None;
            }

            let jam_duration = (now - state.jam_start_time.unwrap()).num_seconds() as f64;

            if jam_duration >= self.config.jam_threshold_seconds {
                if self.should_send_alert(device_id, AlertType::PestleJam, &state) {
                    let alert = Alert {
                        timestamp: now,
                        device_id: device_id.to_string(),
                        alert_type: AlertType::PestleJam,
                        severity: Severity::Critical,
                        message: format!(
                            "Pestle jam detected! Duration: {:.1}s, displacement: {:.4}m",
                            jam_duration, displacement
                        ),
                        resolved: false,
                    };

                    self.publish_alert(&alert).await;
                    self.record_alert(alert.clone());
                    state
                        .last_alert_times
                        .insert(AlertType::PestleJam, now);
                    state.last_jam_time = Some(now);

                    return Some(alert);
                }
            }
        } else {
            if state.jam_start_time.is_some() {
                let resolved_alert = Alert {
                    timestamp: now,
                    device_id: device_id.to_string(),
                    alert_type: AlertType::PestleJam,
                    severity: Severity::Info,
                    message: "Pestle jam resolved".to_string(),
                    resolved: true,
                };
                self.publish_alert(&resolved_alert).await;
                state.jam_start_time = None;
            }
        }

        None
    }

    pub async fn check_and_alert_low_efficiency(
        &self,
        device_id: &str,
        efficiency: f64,
    ) -> Option<Alert> {
        let now = Utc::now();
        let mut states = self.device_states.lock();
        let state = states
            .entry(device_id.to_string())
            .or_insert_with(|| DeviceAlertState::new(device_id.to_string()));

        if efficiency < self.config.low_efficiency_threshold {
            state.consecutive_low_efficiency += 1;

            if state.consecutive_low_efficiency >= 5 {
                if self.should_send_alert(device_id, AlertType::LowEfficiency, &state) {
                    let alert = Alert {
                        timestamp: now,
                        device_id: device_id.to_string(),
                        alert_type: AlertType::LowEfficiency,
                        severity: Severity::Warning,
                        message: format!(
                            "Low crushing efficiency: {:.2}%, threshold: {:.0}%",
                            efficiency * 100.0,
                            self.config.low_efficiency_threshold * 100.0
                        ),
                        resolved: false,
                    };

                    self.publish_alert(&alert).await;
                    self.record_alert(alert.clone());
                    state
                        .last_alert_times
                        .insert(AlertType::LowEfficiency, now);

                    return Some(alert);
                }
            }
        } else {
            state.consecutive_low_efficiency = 0;
        }

        None
    }

    pub async fn check_and_alert_over_speed(
        &self,
        device_id: &str,
        speed: f64,
    ) -> Option<Alert> {
        let now = Utc::now();
        let mut states = self.device_states.lock();
        let state = states
            .entry(device_id.to_string())
            .or_insert_with(|| DeviceAlertState::new(device_id.to_string()));

        if speed > self.config.over_speed_threshold {
            if self.should_send_alert(device_id, AlertType::OverSpeed, &state) {
                let alert = Alert {
                    timestamp: now,
                    device_id: device_id.to_string(),
                    alert_type: AlertType::OverSpeed,
                    severity: Severity::Warning,
                    message: format!(
                        "Water wheel over speed: {:.1} RPM, threshold: {:.0} RPM",
                        speed, self.config.over_speed_threshold
                    ),
                    resolved: false,
                };

                self.publish_alert(&alert).await;
                self.record_alert(alert.clone());
                state
                    .last_alert_times
                    .insert(AlertType::OverSpeed, now);

                return Some(alert);
            }
        }

        None
    }

    pub async fn check_and_alert_high_temp(
        &self,
        device_id: &str,
        temperature: f64,
    ) -> Option<Alert> {
        let now = Utc::now();
        let mut states = self.device_states.lock();
        let state = states
            .entry(device_id.to_string())
            .or_insert_with(|| DeviceAlertState::new(device_id.to_string()));

        if temperature > self.config.high_temp_threshold {
            if self.should_send_alert(device_id, AlertType::HighTemperature, &state) {
                let alert = Alert {
                    timestamp: now,
                    device_id: device_id.to_string(),
                    alert_type: AlertType::HighTemperature,
                    severity: Severity::Warning,
                    message: format!(
                        "High temperature: {:.1}°C, threshold: {:.0}°C",
                        temperature, self.config.high_temp_threshold
                    ),
                    resolved: false,
                };

                self.publish_alert(&alert).await;
                self.record_alert(alert.clone());
                state
                    .last_alert_times
                    .insert(AlertType::HighTemperature, now);

                return Some(alert);
            }
        }

        None
    }

    pub async fn check_and_alert_abnormal_vibration(
        &self,
        device_id: &str,
        vibration: f64,
    ) -> Option<Alert> {
        let now = Utc::now();
        let mut states = self.device_states.lock();
        let state = states
            .entry(device_id.to_string())
            .or_insert_with(|| DeviceAlertState::new(device_id.to_string()));

        if vibration > self.config.abnormal_vibration_threshold {
            if self.should_send_alert(device_id, AlertType::AbnormalVibration, &state) {
                let alert = Alert {
                    timestamp: now,
                    device_id: device_id.to_string(),
                    alert_type: AlertType::AbnormalVibration,
                    severity: Severity::Warning,
                    message: format!(
                        "Abnormal vibration: {:.2} mm/s, threshold: {:.1} mm/s",
                        vibration, self.config.abnormal_vibration_threshold
                    ),
                    resolved: false,
                };

                self.publish_alert(&alert).await;
                self.record_alert(alert.clone());
                state
                    .last_alert_times
                    .insert(AlertType::AbnormalVibration, now);

                return Some(alert);
            }
        }

        None
    }

    fn should_send_alert(
        &self,
        _device_id: &str,
        alert_type: AlertType,
        state: &DeviceAlertState,
    ) -> bool {
        let cooldown_seconds = match alert_type {
            AlertType::PestleJam => 60,
            AlertType::LowEfficiency => 300,
            AlertType::OverSpeed => 120,
            AlertType::HighTemperature => 180,
            AlertType::AbnormalVibration => 120,
        };

        if let Some(last_time) = state.last_alert_times.get(&alert_type) {
            let elapsed = (Utc::now() - *last_time).num_seconds();
            elapsed >= cooldown_seconds
        } else {
            true
        }
    }

    async fn publish_alert(&self, alert: &Alert) {
        if let Some(client) = &self.client {
            let topic = format!(
                "{}/{}/{}",
                self.config.topic_prefix, alert.device_id, alert.alert_type
            );

            let message = AlertMessage {
                timestamp: alert.timestamp.to_rfc3339(),
                device_id: alert.device_id.clone(),
                alert_type: alert.alert_type.to_string(),
                severity: alert.severity.to_string(),
                message: alert.message.clone(),
                value: 0.0,
                threshold: 0.0,
            };

            let payload = match serde_json::to_string(&message) {
                Ok(p) => p,
                Err(e) => {
                    error!("Failed to serialize alert message: {}", e);
                    return;
                }
            };

            match client
                .publish(&topic, QoS::AtLeastOnce, false, payload)
                .await
            {
                Ok(_) => debug!("Alert published to topic: {}", topic),
                Err(e) => error!("Failed to publish alert: {}", e),
            }
        }
    }

    fn record_alert(&self, alert: Alert) {
        let mut alerts = self.recent_alerts.lock();
        let cooldown = chrono::Duration::minutes(30);
        let cooldown_until = alert.timestamp + cooldown;

        alerts.push(AlertRecord {
            alert,
            cooldown_until,
        });

        let now = Utc::now();
        alerts.retain(|r| r.cooldown_until > now);

        if alerts.len() > 1000 {
            alerts.drain(0..alerts.len() - 1000);
        }
    }

    pub fn get_recent_alerts(&self, device_id: Option<&str>, limit: usize) -> Vec<Alert> {
        let alerts = self.recent_alerts.lock();
        alerts
            .iter()
            .filter(|r| {
                if let Some(id) = device_id {
                    r.alert.device_id == id
                } else {
                    true
                }
            })
            .take(limit)
            .map(|r| r.alert.clone())
            .collect()
    }

    pub async fn send_custom_alert(&self, alert: Alert) -> Result<(), AlertError> {
        self.publish_alert(&alert).await;
        self.record_alert(alert);
        Ok(())
    }
}

pub async fn create_alert_manager(config: AlertConfig) -> Result<AlertManager, AlertError> {
    let mut manager = AlertManager::new(config)?;
    manager.connect().await?;
    Ok(manager)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_alert_config_default() {
        let config = AlertConfig::default();
        assert_eq!(config.broker_port, 1883);
        assert!(config.low_efficiency_threshold > 0.0);
    }

    #[test]
    fn test_device_alert_state() {
        let state = DeviceAlertState::new("test-001".to_string());
        assert_eq!(state.device_id, "test-001");
        assert_eq!(state.consecutive_low_efficiency, 0);
    }
}
