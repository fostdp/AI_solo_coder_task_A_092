use std::f64::consts::PI;

use crate::models::{SensorReading, SimulationParams, SimulationState};

pub const GRAVITY: f64 = 9.81;
pub const RESTITUTION_COEFFICIENT: f64 = 0.3;
pub const DAMPING_COEFFICIENT: f64 = 0.98;

pub struct DynamicsSimulator {
    params: SimulationParams,
    state: SimulationState,
    cumulative_impacts: u32,
}

impl DynamicsSimulator {
    pub fn new(params: SimulationParams) -> Self {
        let device_id = params.device_id.clone();
        let initial_size = params.grain_initial_size;
        let state = SimulationState::new(device_id, initial_size);
        Self {
            params,
            state,
            cumulative_impacts: 0,
        }
    }

    pub fn params(&self) -> &SimulationParams {
        &self.params
    }

    pub fn state(&self) -> &SimulationState {
        &self.state
    }

    pub fn set_params(&mut self, params: SimulationParams) {
        self.params = params;
    }

    pub fn step(&mut self, dt: f64, wheel_speed_rpm: f64) -> SimulationStepResult {
        self.state.time += dt;

        let wheel_angular_velocity = wheel_speed_rpm * 2.0 * PI / 60.0;
        self.state.cam_angle += wheel_angular_velocity * dt;
        self.state.cam_angle = self.state.cam_angle % (2.0 * PI);
        self.state.phase = self.state.cam_angle / (2.0 * PI);

        let cam_displacement = self.calculate_cam_displacement(self.state.cam_angle);

        let previous_position = self.state.pestle_position;
        let previous_velocity = self.state.pestle_velocity;

        let (new_position, new_velocity, was_pounding) =
            self.update_pestle_dynamics(cam_displacement, previous_position, previous_velocity, dt);

        self.state.pestle_position = new_position;
        self.state.pestle_velocity = new_velocity;
        self.state.is_pounding = was_pounding;

        let mut impact_energy = 0.0;
        if was_pounding && previous_velocity < 0.0 {
            impact_energy = self.calculate_impact_energy(previous_velocity);
            self.state.impact_energy = impact_energy;
            self.cumulative_impacts += 1;
        }

        let pounding_force = if was_pounding {
            self.calculate_pounding_force(impact_energy, dt)
        } else {
            self.calculate_static_force()
        };

        SimulationStepResult {
            time: self.state.time,
            pestle_position: self.state.pestle_position,
            pestle_velocity: self.state.pestle_velocity,
            cam_angle: self.state.cam_angle,
            pounding_force,
            impact_energy,
            is_pounding: was_pounding,
            cumulative_impacts: self.cumulative_impacts,
        }
    }

    fn calculate_cam_displacement(&self, angle: f64) -> f64 {
        let r = self.params.cam_radius;
        let e = self.params.cam_eccentricity;
        let base_height = r;

        let displacement = r - e * angle.cos() + (r * r - e * e * angle.sin() * angle.sin()).sqrt();
        (displacement - base_height).max(0.0)
    }

    fn update_pestle_dynamics(
        &self,
        cam_displacement: f64,
        _prev_position: f64,
        prev_velocity: f64,
        dt: f64,
    ) -> (f64, f64, bool) {
        let mass = self.params.pestle_mass;
        let length = self.params.pestle_length;

        let max_lift = cam_displacement.max(self.params.cam_eccentricity * 2.0);
        let spring_engage_threshold = max_lift - self.params.buffer_spring_preload;

        let spring_force = if self.state.pestle_position > spring_engage_threshold {
            let compression = self.state.pestle_position - spring_engage_threshold;
            let compression = compression.min(self.params.buffer_spring_max_compression);
            -self.params.buffer_spring_stiffness * compression * (1.0 + compression * 10.0)
        } else {
            0.0
        };

        let damping_force = -DAMPING_COEFFICIENT * prev_velocity;
        let gravity_force = -mass * GRAVITY;

        let cam_force_position = length * 0.3;
        let effective_cam_force = if cam_displacement > 0.0 {
            cam_displacement * 5000.0
        } else {
            0.0
        };

        let net_force = gravity_force + damping_force + spring_force + effective_cam_force;
        let acceleration = net_force / mass;

        let mut new_velocity = prev_velocity + acceleration * dt;
        let mut new_position = self.state.pestle_position + prev_velocity * dt + 0.5 * acceleration * dt * dt;

        let min_position = 0.0;
        let max_position = max_lift + self.params.buffer_spring_max_compression;

        let mut was_pounding = false;

        if new_position <= min_position && new_velocity < 0.0 {
            new_position = min_position;
            new_velocity = -new_velocity * RESTITUTION_COEFFICIENT;
            was_pounding = true;
        }

        if new_position >= max_position && new_velocity > 0.0 {
            new_position = max_position;
            new_velocity = -new_velocity * 0.3;
        }

        (new_position, new_velocity, was_pounding)
    }

    pub fn calculate_impact_energy(&self, velocity: f64) -> f64 {
        let mass = self.params.pestle_mass;
        0.5 * mass * velocity * velocity
    }

    fn calculate_pounding_force(&self, impact_energy: f64, dt: f64) -> f64 {
        if dt <= 0.0 {
            return 0.0;
        }
        let impact_duration = 0.005;
        let mass = self.params.pestle_mass;
        let velocity = (2.0 * impact_energy / mass).sqrt();
        mass * velocity / impact_duration
    }

    fn calculate_static_force(&self) -> f64 {
        self.params.pestle_mass * GRAVITY
    }

    pub fn check_jam_condition(&self, readings: &[SensorReading]) -> bool {
        if readings.len() < 5 {
            return false;
        }

        let recent = &readings[readings.len().saturating_sub(5)..];
        let avg_displacement = recent.iter().map(|r| r.pestle_displacement.abs()).sum::<f64>() / recent.len() as f64;
        let displacement_variance = recent
            .iter()
            .map(|r| (r.pestle_displacement - avg_displacement).powi(2))
            .sum::<f64>()
            / recent.len() as f64;

        let threshold = self.params.cam_eccentricity * 0.1;
        displacement_variance < threshold * threshold && avg_displacement > 0.001
    }

    pub fn simulate_cycle(
        &mut self,
        wheel_speed_rpm: f64,
        steps_per_revolution: usize,
    ) -> Vec<SimulationStepResult> {
        let period = 60.0 / wheel_speed_rpm;
        let dt = period / steps_per_revolution as f64;
        let total_steps = steps_per_revolution;

        let mut results = Vec::with_capacity(total_steps);

        for _ in 0..total_steps {
            let result = self.step(dt, wheel_speed_rpm);
            results.push(result);
        }

        results
    }

    pub fn reset(&mut self) {
        let device_id = self.params.device_id.clone();
        let initial_size = self.params.grain_initial_size;
        self.state = SimulationState::new(device_id, initial_size);
        self.cumulative_impacts = 0;
    }

    pub fn cumulative_impacts(&self) -> u32 {
        self.cumulative_impacts
    }
}

#[derive(Debug, Clone)]
pub struct SimulationStepResult {
    pub time: f64,
    pub pestle_position: f64,
    pub pestle_velocity: f64,
    pub cam_angle: f64,
    pub pounding_force: f64,
    pub impact_energy: f64,
    pub is_pounding: bool,
    pub cumulative_impacts: u32,
}

pub struct CamMechanics {
    pub base_radius: f64,
    pub eccentricity: f64,
    pub lift: f64,
    pub dwell_angle: f64,
    pub return_angle: f64,
}

impl CamMechanics {
    pub fn new(base_radius: f64, eccentricity: f64) -> Self {
        Self {
            base_radius,
            eccentricity,
            lift: 2.0 * eccentricity,
            dwell_angle: PI / 4.0,
            return_angle: PI / 2.0,
        }
    }

    pub fn displacement(&self, angle: f64) -> f64 {
        let normalized_angle = angle % (2.0 * PI);

        if normalized_angle < PI {
            let t = normalized_angle / PI;
            self.eccentricity * (1.0 - (t * PI).cos())
        } else if normalized_angle < PI + self.dwell_angle {
            2.0 * self.eccentricity
        } else {
            let return_start = PI + self.dwell_angle;
            let t = (normalized_angle - return_start) / self.return_angle;
            if t < 1.0 {
                2.0 * self.eccentricity * (1.0 - t)
            } else {
                0.0
            }
        }
    }

    pub fn velocity(&self, angle: f64, angular_velocity: f64) -> f64 {
        let normalized_angle = angle % (2.0 * PI);

        if normalized_angle < PI {
            let t = normalized_angle / PI;
            self.eccentricity * PI * (t * PI).sin() * angular_velocity / PI
        } else if normalized_angle < PI + self.dwell_angle {
            0.0
        } else {
            let return_start = PI + self.dwell_angle;
            let t = (normalized_angle - return_start) / self.return_angle;
            if t < 1.0 {
                -2.0 * self.eccentricity * angular_velocity / self.return_angle
            } else {
                0.0
            }
        }
    }

    pub fn acceleration(&self, angle: f64, angular_velocity: f64) -> f64 {
        let normalized_angle = angle % (2.0 * PI);

        if normalized_angle < PI {
            let t = normalized_angle / PI;
            self.eccentricity * PI * PI * (t * PI).cos() * angular_velocity * angular_velocity / PI / PI
        } else {
            0.0
        }
    }
}

pub struct CollisionModel {
    pub restitution: f64,
    pub friction: f64,
    pub youngs_modulus: f64,
    pub poisson_ratio: f64,
}

impl Default for CollisionModel {
    fn default() -> Self {
        Self {
            restitution: RESTITUTION_COEFFICIENT,
            friction: 0.3,
            youngs_modulus: 200e9,
            poisson_ratio: 0.3,
        }
    }
}

impl CollisionModel {
    pub fn calculate_impact_force(&self, mass: f64, velocity: f64, impact_duration: f64) -> f64 {
        if impact_duration <= 0.0 {
            return 0.0;
        }
        let delta_v = velocity * (1.0 + self.restitution);
        mass * delta_v / impact_duration
    }

    pub fn calculate_impact_duration(
        &self,
        mass: f64,
        velocity: f64,
        contact_radius: f64,
    ) -> f64 {
        let equivalent_modulus = self.youngs_modulus / (2.0 * (1.0 - self.poisson_ratio * self.poisson_ratio));
        let delta = (15.0 * mass * mass * velocity * velocity / (16.0 * equivalent_modulus * contact_radius.sqrt())).powf(0.4);
        2.87 * (mass * mass / (equivalent_modulus * equivalent_modulus * contact_radius * velocity)).powf(0.2)
    }

    pub fn calculate_energy_dissipated(&self, mass: f64, velocity: f64) -> f64 {
        let kinetic_energy = 0.5 * mass * velocity * velocity;
        kinetic_energy * (1.0 - self.restitution * self.restitution)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cam_displacement() {
        let cam = CamMechanics::new(0.3, 0.15);

        let d0 = cam.displacement(0.0);
        assert!(d0.abs() < 1e-6);

        let d_pi = cam.displacement(PI);
        assert!((d_pi - 2.0 * 0.15).abs() < 1e-3);

        let d_2pi = cam.displacement(2.0 * PI);
        assert!(d_2pi.abs() < 1e-3);
    }

    #[test]
    fn test_simulation_step() {
        let params = SimulationParams::default();
        let mut sim = DynamicsSimulator::new(params);

        let result = sim.step(0.01, 30.0);
        assert!(result.time > 0.0);
        assert!(result.pestle_position >= 0.0);
    }

    #[test]
    fn test_impact_energy() {
        let params = SimulationParams::default();
        let sim = DynamicsSimulator::new(params);

        let energy = sim.calculate_impact_energy(2.0);
        let expected = 0.5 * 25.0 * 4.0;
        assert!((energy - expected).abs() < 1e-6);
    }

    #[test]
    fn test_collision_force() {
        let collision = CollisionModel::default();
        let force = collision.calculate_impact_force(25.0, 2.0, 0.01);
        assert!(force > 0.0);
    }
}
