use crate::config_loader::{DYNAMICS_PARAMS, SYSTEM_CONFIG};
use crate::messages::{
    CrushingResult, DynamicsResult, ModuleMessage, ModuleReceiver, ModuleSender,
};
use crate::models::SimulationParams;
use chrono::Utc;
use std::collections::HashMap;
use tracing::{debug, error, info, warn};

#[derive(Debug, Clone)]
struct DeviceState {
    params: SimulationParams,
    cam_angle: f64,
    pestle_position: f64,
    pestle_velocity: f64,
    cumulative_impacts: u64,
    last_update: chrono::DateTime<Utc>,
}

pub struct DynamicsSimulator {
    receiver: ModuleReceiver,
    analyzer_sender: ModuleSender,
    db_sender: ModuleSender,
    devices: HashMap<String, DeviceState>,
}

impl DynamicsSimulator {
    pub fn new(
        receiver: ModuleReceiver,
        analyzer_sender: ModuleSender,
        db_sender: ModuleSender,
    ) -> Self {
        Self {
            receiver,
            analyzer_sender,
            db_sender,
            devices: HashMap::new(),
        }
    }

    pub async fn run(mut self) {
        info!("Dynamics Simulator module started");

        while let Some(msg) = self.receiver.recv().await {
            match msg {
                ModuleMessage::SensorData(data) => {
                    let result = self.process_sensor_data(data).await;
                    if let Some(dyn_result) = result {
                        self.dispatch_result(dyn_result).await;
                    }
                }
                ModuleMessage::UpdateParams(params) => {
                    self.update_params(params);
                }
                ModuleMessage::Reset(device_id) => {
                    self.reset_device(&device_id);
                }
                ModuleMessage::Shutdown => {
                    info!("Dynamics Simulator received shutdown signal");
                    break;
                }
                _ => {
                    debug!("Dynamics Simulator received unexpected message type");
                }
            }
        }

        info!("Dynamics Simulator module stopped");
    }

    fn get_or_create_device(&mut self, params: &SimulationParams) -> &mut DeviceState {
        let device_id = params.device_id.clone();
        if !self.devices.contains_key(&device_id) {
            self.devices.insert(
                device_id.clone(),
                DeviceState {
                    params: params.clone(),
                    cam_angle: 0.0,
                    pestle_position: 0.0,
                    pestle_velocity: 0.0,
                    cumulative_impacts: 0,
                    last_update: Utc::now(),
                },
            );
        }
        self.devices.get_mut(&device_id).unwrap()
    }

    async fn process_sensor_data(
        &mut self,
        data: crate::messages::ValidatedSensorData,
    ) -> Option<DynamicsResult> {
        let reading = &data.reading;
        let device_id = &reading.device_id;

        let params = SimulationParams {
            device_id: device_id.clone(),
            cam_radius: 0.3,
            cam_eccentricity: 0.15,
            pestle_mass: 25.0,
            pestle_length: DYNAMICS_PARAMS.pestle_length,
            grain_initial_size: 5.0,
            grain_hardness: 0.8,
            moisture_content: reading.moisture_content,
            buffer_spring_stiffness: DYNAMICS_PARAMS.buffer_spring.stiffness,
            buffer_spring_preload: DYNAMICS_PARAMS.buffer_spring.preload,
            buffer_spring_max_compression: DYNAMICS_PARAMS.buffer_spring.max_compression,
            updated_at: Utc::now(),
        };

        let state = self.get_or_create_device(&params);
        state.params.moisture_content = reading.moisture_content;

        let dt = SYSTEM_CONFIG.simulation.default_dt;

        let omega_rpm = reading.water_wheel_speed;
        let omega = omega_rpm * std::f64::consts::PI / 30.0;

        state.cam_angle += omega * dt;
        if state.cam_angle >= 2.0 * std::f64::consts::PI {
            state.cam_angle -= 2.0 * std::f64::consts::PI;
        }

        let cam_displacement = self.calculate_cam_displacement(
            state.cam_angle,
            state.params.cam_radius,
            state.params.cam_eccentricity,
        );

        let (new_position, new_velocity, spring_force, was_pounding, impact_energy_opt) =
            self.update_pestle_dynamics(
                cam_displacement,
                state.pestle_position,
                state.pestle_velocity,
                dt,
                &state.params,
            );

        state.pestle_position = new_position;
        state.pestle_velocity = new_velocity;
        state.last_update = Utc::now();

        if was_pounding {
            state.cumulative_impacts += 1;
            debug!(
                "Device {} pounding event #{}, energy: {:.2}J",
                device_id,
                state.cumulative_impacts,
                impact_energy_opt.unwrap_or(0.0)
            );
        }

        let pounding_force = if was_pounding && impact_energy_opt.is_some() {
            let impact_energy = impact_energy_opt.unwrap();
            let impact_velocity = (2.0 * impact_energy / state.params.pestle_mass).sqrt();
            state.params.pestle_mass * impact_velocity / DYNAMICS_PARAMS.pounding.impact_duration
        } else {
            state.params.pestle_mass * DYNAMICS_PARAMS.gravity
        };

        let result = DynamicsResult {
            device_id: device_id.clone(),
            timestamp: Utc::now(),
            cam_angle: state.cam_angle,
            cam_displacement,
            pestle_position: state.pestle_position,
            pestle_velocity: state.pestle_velocity,
            impact_energy: impact_energy_opt,
            pounding_force,
            was_pounding,
            spring_force,
            sensor_reading: reading.clone(),
        };

        Some(result)
    }

    fn calculate_cam_displacement(&self, angle: f64, radius: f64, eccentricity: f64) -> f64 {
        let term1 = radius - eccentricity * angle.cos();
        let term2 = (radius * radius - eccentricity * eccentricity * angle.sin().powi(2)).sqrt();
        term1 + term2 - radius
    }

    fn update_pestle_dynamics(
        &self,
        cam_displacement: f64,
        prev_position: f64,
        prev_velocity: f64,
        dt: f64,
        params: &SimulationParams,
    ) -> (f64, f64, f64, bool, Option<f64>) {
        let max_lift = cam_displacement.max(params.cam_eccentricity * 2.0);
        let spring_engage_threshold = max_lift - params.buffer_spring_preload;

        let spring_force = if prev_position > spring_engage_threshold {
            let compression = prev_position - spring_engage_threshold;
            let compression = compression.min(params.buffer_spring_max_compression);
            -params.buffer_spring_stiffness
                * compression
                * (1.0 + compression * DYNAMICS_PARAMS.buffer_spring.nonlinear_factor)
        } else {
            0.0
        };

        let damping_force = -DYNAMICS_PARAMS.damping_coefficient * prev_velocity;
        let gravity_force = -params.pestle_mass * DYNAMICS_PARAMS.gravity;

        let effective_cam_force = if cam_displacement > 0.0 {
            cam_displacement * DYNAMICS_PARAMS.cam_force_gain
        } else {
            0.0
        };

        let net_force = gravity_force + damping_force + spring_force + effective_cam_force;
        let acceleration = net_force / params.pestle_mass;

        let mut new_velocity = prev_velocity + acceleration * dt;
        let mut new_position = prev_position + prev_velocity * dt + 0.5 * acceleration * dt * dt;

        let min_position = 0.0;
        let max_position = max_lift + params.buffer_spring_max_compression;

        let mut was_pounding = false;
        let mut impact_energy = None;

        if new_position <= min_position && new_velocity < 0.0 {
            new_position = min_position;
            if new_velocity.abs() > DYNAMICS_PARAMS.pounding.min_velocity_for_impact {
                was_pounding = true;
                impact_energy = Some(0.5 * params.pestle_mass * new_velocity * new_velocity);
            }
            new_velocity = -new_velocity * DYNAMICS_PARAMS.restitution_coefficient;
        }

        if new_position >= max_position && new_velocity > 0.0 {
            new_position = max_position;
            new_velocity = -new_velocity * DYNAMICS_PARAMS.pounding.top_bounce_factor;
        }

        (new_position, new_velocity, spring_force, was_pounding, impact_energy)
    }

    async fn dispatch_result(&self, result: DynamicsResult) {
        let for_analyzer = ModuleMessage::DynamicsResult(result.clone());
        let for_db = ModuleMessage::DynamicsResult(result.clone());

        if let Err(e) = self.analyzer_sender.send(for_analyzer).await {
            error!("Failed to send dynamics result to analyzer: {}", e);
        }

        if let Err(e) = self.db_sender.send(for_db).await {
            error!("Failed to send dynamics result to database: {}", e);
        }

        debug!(
            "Dispatched dynamics result for {}, pounding: {}",
            result.device_id, result.was_pounding
        );
    }

    fn update_params(&mut self, params: SimulationParams) {
        let device_id = params.device_id.clone();
        if let Some(state) = self.devices.get_mut(&device_id) {
            state.params = params;
            info!("Updated simulation parameters for device: {}", device_id);
        } else {
            self.devices.insert(
                device_id.clone(),
                DeviceState {
                    params,
                    cam_angle: 0.0,
                    pestle_position: 0.0,
                    pestle_velocity: 0.0,
                    cumulative_impacts: 0,
                    last_update: Utc::now(),
                },
            );
            info!("Created new device state for: {}", device_id);
        }
    }

    fn reset_device(&mut self, device_id: &str) {
        if let Some(state) = self.devices.get_mut(device_id) {
            state.cam_angle = 0.0;
            state.pestle_position = 0.0;
            state.pestle_velocity = 0.0;
            state.cumulative_impacts = 0;
            state.last_update = Utc::now();
            info!("Reset dynamics simulator for device: {}", device_id);
        }
    }
}

pub async fn run_dynamics_simulator(
    receiver: ModuleReceiver,
    analyzer_sender: ModuleSender,
    db_sender: ModuleSender,
) {
    let simulator = DynamicsSimulator::new(receiver, analyzer_sender, db_sender);
    simulator.run().await;
}
