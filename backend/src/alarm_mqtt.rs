use crate::config_loader::{SYSTEM_CONFIG};
use crate::messages::{
    AlarmEvent, AlarmLevel, ModuleMessage, ModuleReceiver,
};
use chrono::{DateTime, Duration, Utc};
use rumqttc::{AsyncClient, MqttOptions, QoS};
use std::collections::HashMap;
use std::time::Duration as StdDuration;
use tracing::{debug, error, info, warn};

#[derive(Debug, Clone)]
struct AlertState {
    last_alert_time: HashMap<String, DateTime<Utc>>,
    active_alerts: Vec<ActiveAlert>,
    connected: bool,
}

#[derive(Debug, Clone)]
struct ActiveAlert {
    event: AlarmEvent,
    created_at: DateTime<Utc>,
    ack: bool,
}

pub struct AlarmMqttService {
    receiver: ModuleReceiver,
    alert_state: AlertState,
    mqtt_client: Option<AsyncClient>,
    db_sender: Option<crate::messages::ModuleSender>,
}

impl AlarmMqttService {
    pub fn new(
        receiver: ModuleReceiver,
        db_sender: Option<crate::messages::ModuleSender>,
    ) -> Self {
        Self {
            receiver,
            alert_state: AlertState {
                last_alert_time: HashMap::new(),
                active_alerts: Vec::new(),
                connected: false,
            },
            mqtt_client: None,
            db_sender,
        }
    }

    pub async fn run(mut self) {
        info!("Alarm MQTT Service starting...");

        self.initialize_mqtt().await;

        loop {
            tokio::select! {
                Some(msg) = self.receiver.recv() => {
                    match msg {
                        ModuleMessage::SensorData(data) => {
                            self.process_sensor_data(data).await;
                        }
                        ModuleMessage::Alarm(alarm) => {
                            self.process_alarm(alarm).await;
                        }
                        ModuleMessage::Reset(device_id) => {
                            self.reset_alerts_for_device(&device_id);
                        }
                        ModuleMessage::Shutdown => {
                            info!("Alarm MQTT Service received shutdown signal");
                            if let Some(client) = &self.mqtt_client {
                                if let Err(e) = client.disconnect().await {
                                    error!("Failed to disconnect MQTT client: {}", e);
                                }
                            }
                            break;
                        }
                        _ => {
                            debug!("Alarm MQTT Service received unexpected message type");
                        }
                    }
                }
            }
        }

        info!("Alarm MQTT Service stopped");
    }

    async fn initialize_mqtt(&mut self) {
        let mqtt_config = &SYSTEM_CONFIG.mqtt;

        let mut options = MqttOptions::new(
            &mqtt_config.client_id,
            "localhost",
            1883,
        );
        options.set_keep_alive(StdDuration::from_secs(
            mqtt_config.connection_timeout_seconds,
        ));

        match AsyncClient::new(options, 10) {
            (client, mut eventloop) => {
                self.mqtt_client = Some(client.clone());
                self.alert_state.connected = true;

                tokio::spawn(async move {
                    loop {
                        match eventloop.poll().await {
                            Ok(notification) => {
                                debug!("MQTT notification: {:?}", notification);
                            }
                            Err(e) => {
                                warn!("MQTT connection error: {}", e);
                                tokio::time::sleep(StdDuration::from_secs(
                                    SYSTEM_CONFIG.mqtt.reconnect_interval_seconds,
                                ))
                                .await;
                            }
                        }
                    }
                });

                info!("MQTT client initialized: {}", mqtt_config.broker_url);
            }
            Err(e) => {
                error!("Failed to create MQTT client: {}", e);
                self.alert_state.connected = false;
            }
        }
    }

    async fn process_sensor_data(&mut self, data: crate::messages::ValidatedSensorData) {
        let reading = &data.reading;
        let device_id = &reading.device_id;
        let thresholds = &SYSTEM_CONFIG.alert_thresholds;

        if reading.water_wheel_speed > thresholds.overspeed_rpm {
            if self.should_send_alert(device_id, "overspeed", thresholds.overspeed_cooldown_seconds)
            {
                let alarm = AlarmEvent::Overspeed {
                    device_id: device_id.clone(),
                    timestamp: Utc::now(),
                    speed: reading.water_wheel_speed,
                    threshold: thresholds.overspeed_rpm,
                    level: AlarmLevel::Warning,
                };
                self.process_alarm(alarm).await;
            }
        }

        if reading.temperature > thresholds.overheat_celsius {
            if self.should_send_alert(device_id, "overheat", thresholds.overheat_cooldown_seconds)
            {
                let alarm = AlarmEvent::Overheat {
                    device_id: device_id.clone(),
                    timestamp: Utc::now(),
                    temperature: reading.temperature,
                    threshold: thresholds.overheat_celsius,
                    level: AlarmLevel::Warning,
                };
                self.process_alarm(alarm).await;
            }
        }

        if reading.vibration > thresholds.abnormal_vibration {
            if self.should_send_alert(
                device_id,
                "vibration",
                thresholds.vibration_cooldown_seconds,
            ) {
                let alarm = AlarmEvent::AbnormalVibration {
                    device_id: device_id.clone(),
                    timestamp: Utc::now(),
                    vibration: reading.vibration,
                    threshold: thresholds.abnormal_vibration,
                    level: AlarmLevel::Warning,
                };
                self.process_alarm(alarm).await;
            }
        }
    }

    fn should_send_alert(
        &mut self,
        device_id: &str,
        alert_type: &str,
        cooldown_seconds: u64,
    ) -> bool {
        let key = format!("{}:{}", device_id, alert_type);
        let now = Utc::now();
        let cooldown = Duration::seconds(cooldown_seconds as i64);

        if let Some(last_time) = self.alert_state.last_alert_time.get(&key) {
            if now - *last_time < cooldown {
                return false;
            }
        }

        self.alert_state
            .last_alert_time
            .insert(key, now);
        true
    }

    async fn process_alarm(&mut self, alarm: AlarmEvent) {
        info!(
            "Alarm triggered: {:?} for device {}",
            alarm,
            alarm.device_id()
        );

        self.alert_state.active_alerts.push(ActiveAlert {
            event: alarm.clone(),
            created_at: Utc::now(),
            ack: false,
        });

        if self.alert_state.active_alerts.len() > 1000 {
            self.alert_state.active_alerts.remove(0);
        }

        self.publish_alarm_mqtt(&alarm).await;

        if let Some(db_sender) = &self.db_sender {
            if let Err(e) = db_sender.send(ModuleMessage::Alarm(alarm.clone())).await {
                error!("Failed to send alarm to database writer: {}", e);
            }
        }
    }

    async fn publish_alarm_mqtt(&self, alarm: &AlarmEvent) {
        let client = match &self.mqtt_client {
            Some(c) => c,
            None => {
                warn!("MQTT client not initialized, cannot publish alarm");
                return;
            }
        };

        if !self.alert_state.connected {
            warn!("MQTT not connected, skipping alarm publish");
            return;
        }

        let topic = format!(
            "{}/{}/{}",
            SYSTEM_CONFIG.mqtt.topic_prefix,
            alarm.device_id(),
            alarm.alert_type()
        );

        let payload = match serde_json::to_string(alarm) {
            Ok(p) => p,
            Err(e) => {
                error!("Failed to serialize alarm: {}", e);
                return;
            }
        };

        match client
            .publish(
                topic.clone(),
                QoS::AtLeastOnce,
                false,
                payload.clone(),
            )
            .await
        {
            Ok(_) => {
                info!("Alarm published to MQTT topic: {}", topic);
                debug!("Alarm payload: {}", payload);
            }
            Err(e) => {
                error!("Failed to publish alarm to MQTT: {}", e);
            }
        }
    }

    fn reset_alerts_for_device(&mut self, device_id: &str) {
        self.alert_state
            .last_alert_time
            .retain(|key, _| !key.starts_with(&format!("{}:", device_id)));
        self.alert_state
            .active_alerts
            .retain(|alert| alert.event.device_id() != device_id);
        info!("Reset alerts for device: {}", device_id);
    }
}

impl AlarmEvent {
    pub fn device_id(&self) -> &str {
        match self {
            AlarmEvent::Overspeed { device_id, .. } => device_id,
            AlarmEvent::Overheat { device_id, .. } => device_id,
            AlarmEvent::AbnormalVibration { device_id, .. } => device_id,
            AlarmEvent::PestleJam { device_id, .. } => device_id,
            AlarmEvent::LowEfficiency { device_id, .. } => device_id,
        }
    }

    pub fn alert_type(&self) -> &str {
        match self {
            AlarmEvent::Overspeed { .. } => "overspeed",
            AlarmEvent::Overheat { .. } => "overheat",
            AlarmEvent::AbnormalVibration { .. } => "vibration",
            AlarmEvent::PestleJam { .. } => "jam",
            AlarmEvent::LowEfficiency { .. } => "low_efficiency",
        }
    }

    pub fn timestamp(&self) -> &DateTime<Utc> {
        match self {
            AlarmEvent::Overspeed { timestamp, .. } => timestamp,
            AlarmEvent::Overheat { timestamp, .. } => timestamp,
            AlarmEvent::AbnormalVibration { timestamp, .. } => timestamp,
            AlarmEvent::PestleJam { timestamp, .. } => timestamp,
            AlarmEvent::LowEfficiency { timestamp, .. } => timestamp,
        }
    }
}

pub async fn run_alarm_mqtt(
    receiver: ModuleReceiver,
    db_sender: Option<crate::messages::ModuleSender>,
) {
    let service = AlarmMqttService::new(receiver, db_sender);
    service.run().await;
}
