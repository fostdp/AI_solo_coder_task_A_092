use crate::config_loader::{PARTICLE_PARAMS, SYSTEM_CONFIG};
use crate::messages::{
    AlarmEvent, AlarmLevel, CrushingResult, DynamicsResult, ModuleMessage, ModuleReceiver,
    ModuleSender,
};
use crate::models::{EfficiencyMetrics, SimulationParams};
use chrono::Utc;
use rand::Rng;
use rand_distr::{Normal, Weibull};
use std::collections::{HashMap, VecDeque};
use tracing::{debug, error, info};

#[derive(Debug, Clone)]
struct Particle {
    size: f64,
    mass: f64,
}

#[derive(Debug, Clone)]
struct ParticleSizeDistribution {
    initial_size: f64,
    hardness: f64,
    moisture_content: f64,
    particles: Vec<Particle>,
    total_initial_mass: f64,
}

impl ParticleSizeDistribution {
    fn new(initial_size: f64, hardness: f64, moisture_content: f64) -> Self {
        let mut rng = rand::thread_rng();
        let normal = Normal::new(
            initial_size,
            initial_size * PARTICLE_PARAMS.particle_breakage.normal_std_factor,
        )
        .unwrap();

        let initial_count = PARTICLE_PARAMS.particle_breakage.initial_particle_count;
        let mut particles = Vec::with_capacity(initial_count);
        let mut total_mass = 0.0;

        for _ in 0..initial_count {
            let size = normal.sample(&mut rng).max(initial_size * 0.5);
            let mass = size.powi(3) * PARTICLE_PARAMS.efficiency.mass_density;
            total_mass += mass;
            particles.push(Particle { size, mass });
        }

        Self {
            initial_size,
            hardness,
            moisture_content,
            particles,
            total_initial_mass: total_mass,
        }
    }

    fn calculate_moisture_correction(&self) -> f64 {
        let mc = self.moisture_content;
        let optimal_mc = PARTICLE_PARAMS.moisture.optimal_content;
        if mc <= optimal_mc {
            1.0
        } else {
            let excess_moisture = mc - optimal_mc;
            let correction_factor =
                (-excess_moisture * PARTICLE_PARAMS.moisture.excess_decay_rate).exp();
            let plasticizing_effect =
                1.0 - excess_moisture * PARTICLE_PARAMS.moisture.plasticizing_coefficient;
            correction_factor.max(PARTICLE_PARAMS.moisture.min_correction_factor)
                * plasticizing_effect.max(PARTICLE_PARAMS.moisture.min_correction_factor)
        }
    }

    fn apply_impact(
        &mut self,
        impact_energy: f64,
        pestle_mass: f64,
    ) -> (usize, usize, f64, f64) {
        let mut rng = rand::thread_rng();
        let mut new_particles = Vec::new();
        let mut survived = Vec::new();
        let mut broken_count = 0;

        let moisture_correction = self.calculate_moisture_correction();
        let stress = impact_energy / (pestle_mass * 0.01).max(0.001);
        let weibull = Weibull::new(
            self.hardness * PARTICLE_PARAMS.particle_breakage.weibull_scale
                * PARTICLE_PARAMS.particle_breakage.hardness_scale_factor,
            PARTICLE_PARAMS.particle_breakage.weibull_shape,
        )
        .unwrap();

        for particle in &self.particles {
            let breakage_prob = weibull.cdf(&stress)
                * (particle.size / self.initial_size)
                * moisture_correction;

            if rng.gen_bool(breakage_prob.min(1.0).max(0.0)) {
                broken_count += 1;
                let fragments =
                    self.break_particle(particle, impact_energy, moisture_correction);
                new_particles.extend(fragments);
            } else {
                survived.push(particle.clone());
            }
        }

        self.particles = survived;
        self.particles.extend(new_particles);

        let new_particle_count = broken_count * 3;

        let total_mass: f64 = self.particles.iter().map(|p| p.mass).sum();
        let weighted_size: f64 = self
            .particles
            .iter()
            .map(|p| p.size * p.mass)
            .sum::<f64>()
            / total_mass.max(0.0001);

        let reduction_ratio = 1.0 - (weighted_size / self.initial_size);

        (
            broken_count,
            new_particle_count,
            weighted_size,
            reduction_ratio,
        )
    }

    fn break_particle(
        &self,
        particle: &Particle,
        _impact_energy: f64,
        moisture_correction: f64,
    ) -> Vec<Particle> {
        let mut rng = rand::thread_rng();
        let frag_range = &PARTICLE_PARAMS.particle_breakage.fragments_per_breakage;
        let size_range = &PARTICLE_PARAMS.particle_breakage.fragment_size_ratio;

        let base_fragments = rng.gen_range(frag_range.min..=frag_range.max);
        let num_fragments =
            (base_fragments as f64 * moisture_correction.sqrt()).max(2.0) as usize;
        let mut fragments = Vec::with_capacity(num_fragments);

        let size_scale = (rng.gen_range(size_range.min as f64..=size_range.max as f64))
            * moisture_correction.sqrt().max(0.5);
        let fragment_size = particle.size * size_scale;

        let normal = Normal::new(
            fragment_size,
            fragment_size * PARTICLE_PARAMS.particle_breakage.normal_std_factor,
        )
        .unwrap();

        for _ in 0..num_fragments {
            let size = normal.sample(&mut rng).max(particle.size * 0.05);
            let mass = size.powi(3) * PARTICLE_PARAMS.efficiency.mass_density;
            fragments.push(Particle { size, mass });
        }

        fragments
    }
}

#[derive(Debug, Clone)]
struct DeviceAnalyzer {
    params: SimulationParams,
    particle_distribution: ParticleSizeDistribution,
    cumulative_energy: f64,
    impact_count: u64,
    history: VecDeque<EfficiencyMetrics>,
}

pub struct CrushingAnalyzer {
    receiver: ModuleReceiver,
    alarm_sender: ModuleSender,
    db_sender: ModuleSender,
    devices: HashMap<String, DeviceAnalyzer>,
}

impl CrushingAnalyzer {
    pub fn new(
        receiver: ModuleReceiver,
        alarm_sender: ModuleSender,
        db_sender: ModuleSender,
    ) -> Self {
        Self {
            receiver,
            alarm_sender,
            db_sender,
            devices: HashMap::new(),
        }
    }

    pub async fn run(mut self) {
        info!("Crushing Analyzer module started");

        while let Some(msg) = self.receiver.recv().await {
            match msg {
                ModuleMessage::DynamicsResult(dyn_result) => {
                    let crushing = self.process_dynamics_result(dyn_result).await;
                    if let Some(result) = crushing {
                        self.dispatch_result(result).await;
                    }
                }
                ModuleMessage::UpdateParams(params) => {
                    self.update_params(params);
                }
                ModuleMessage::Reset(device_id) => {
                    self.reset_device(&device_id);
                }
                ModuleMessage::Shutdown => {
                    info!("Crushing Analyzer received shutdown signal");
                    break;
                }
                _ => {
                    debug!("Crushing Analyzer received unexpected message type");
                }
            }
        }

        info!("Crushing Analyzer module stopped");
    }

    fn get_or_create_device(&mut self, device_id: &str) -> &mut DeviceAnalyzer {
        if !self.devices.contains_key(device_id) {
            let params = SimulationParams::default();
            self.devices.insert(
                device_id.to_string(),
                DeviceAnalyzer {
                    params: params.clone(),
                    particle_distribution: ParticleSizeDistribution::new(
                        params.grain_initial_size,
                        params.grain_hardness,
                        params.moisture_content,
                    ),
                    cumulative_energy: 0.0,
                    impact_count: 0,
                    history: VecDeque::with_capacity(100),
                },
            );
        }
        self.devices.get_mut(device_id).unwrap()
    }

    async fn process_dynamics_result(
        &mut self,
        dyn_result: DynamicsResult,
    ) -> Option<CrushingResult> {
        if !dyn_result.was_pounding {
            return None;
        }

        let impact_energy = dyn_result.impact_energy?;
        let device_id = dyn_result.device_id.clone();

        let device = self.get_or_create_device(&device_id);
        device
            .particle_distribution
            .moisture_content = dyn_result.sensor_reading.moisture_content;
        device.params.moisture_content = dyn_result.sensor_reading.moisture_content;

        let (broken_count, new_particle_count, average_size, reduction_ratio) = device
            .particle_distribution
            .apply_impact(impact_energy, device.params.pestle_mass);

        device.cumulative_energy += impact_energy;
        device.impact_count += 1;

        let metrics = self.calculate_efficiency_metrics(
            &dyn_result,
            impact_energy,
            average_size,
            reduction_ratio,
            device,
        );

        device.history.push_back(metrics.clone());
        if device.history.len() > 100 {
            device.history.pop_front();
        }

        let result = CrushingResult {
            device_id: device_id.clone(),
            timestamp: Utc::now(),
            impact_energy,
            broken_count,
            new_particle_count,
            average_size,
            reduction_ratio,
            efficiency: metrics.efficiency,
            metrics: metrics.clone(),
            dynamics_result: dyn_result,
        };

        if metrics.efficiency < SYSTEM_CONFIG.alert_thresholds.low_efficiency {
            self.send_low_efficiency_alarm(&device_id, metrics.efficiency)
                .await;
        }

        Some(result)
    }

    fn calculate_efficiency_metrics(
        &self,
        dyn_result: &DynamicsResult,
        impact_energy: f64,
        average_size: f64,
        reduction_ratio: f64,
        device: &DeviceAnalyzer,
    ) -> EfficiencyMetrics {
        let f80 = device.particle_distribution.initial_size;
        let p80 = average_size;

        let bond_work_index = PARTICLE_PARAMS.efficiency.bond_work_index;
        let work_index_factor = PARTICLE_PARAMS.efficiency.work_index_factor;

        let theoretical_energy = if p80 > 0.0 && f80 > p80 {
            bond_work_index
                * work_index_factor
                * (1.0 / p80.sqrt() - 1.0 / f80.sqrt())
        } else {
            0.0
        };

        let efficiency = if impact_energy > 0.0 {
            (theoretical_energy / impact_energy).min(1.0).max(0.0)
        } else {
            0.0
        };

        let total_mass: f64 = device.particle_distribution.particles.iter().map(|p| p.mass).sum();
        let fine_mass: f64 = device
            .particle_distribution
            .particles
            .iter()
            .filter(|p| p.size < PARTICLE_PARAMS.efficiency.fine_particle_threshold)
            .map(|p| p.mass)
            .sum();
        let fine_fraction = fine_mass / total_mass.max(0.0001);

        let throughput = total_mass * fine_fraction / 1.0;

        let specific_energy = if throughput > 0.0 {
            device.cumulative_energy / throughput.max(0.001)
        } else {
            0.0
        };

        EfficiencyMetrics {
            timestamp: Utc::now(),
            device_id: dyn_result.device_id.clone(),
            theoretical_energy,
            actual_energy: impact_energy,
            efficiency,
            reduction_ratio,
            average_particle_size: average_size,
            throughput,
            specific_energy,
            cumulative_impact_energy: device.cumulative_energy,
            total_impacts: device.impact_count,
        }
    }

    async fn send_low_efficiency_alarm(&self, device_id: &str, efficiency: f64) {
        let alarm = AlarmEvent::LowEfficiency {
            device_id: device_id.to_string(),
            timestamp: Utc::now(),
            efficiency,
            threshold: SYSTEM_CONFIG.alert_thresholds.low_efficiency,
            level: AlarmLevel::Warning,
        };

        if let Err(e) = self.alarm_sender.send(ModuleMessage::Alarm(alarm)).await {
            error!("Failed to send low efficiency alarm: {}", e);
        }
    }

    async fn dispatch_result(&self, result: CrushingResult) {
        let for_db = ModuleMessage::CrushingResult(result.clone());

        if let Err(e) = self.db_sender.send(for_db).await {
            error!("Failed to send crushing result to database: {}", e);
        }

        debug!(
            "Processed crushing for {}: efficiency={:.3}, broken={}",
            result.device_id, result.efficiency, result.broken_count
        );
    }

    fn update_params(&mut self, params: SimulationParams) {
        let device_id = params.device_id.clone();
        if let Some(device) = self.devices.get_mut(&device_id) {
            device.params = params.clone();
            device.particle_distribution = ParticleSizeDistribution::new(
                params.grain_initial_size,
                params.grain_hardness,
                params.moisture_content,
            );
            info!("Updated crushing analyzer parameters for device: {}", device_id);
        } else {
            self.devices.insert(
                device_id.clone(),
                DeviceAnalyzer {
                    params: params.clone(),
                    particle_distribution: ParticleSizeDistribution::new(
                        params.grain_initial_size,
                        params.grain_hardness,
                        params.moisture_content,
                    ),
                    cumulative_energy: 0.0,
                    impact_count: 0,
                    history: VecDeque::with_capacity(100),
                },
            );
            info!("Created new analyzer state for: {}", device_id);
        }
    }

    fn reset_device(&mut self, device_id: &str) {
        if let Some(device) = self.devices.get_mut(device_id) {
            device.particle_distribution = ParticleSizeDistribution::new(
                device.params.grain_initial_size,
                device.params.grain_hardness,
                device.params.moisture_content,
            );
            device.cumulative_energy = 0.0;
            device.impact_count = 0;
            device.history.clear();
            info!("Reset crushing analyzer for device: {}", device_id);
        }
    }
}

pub async fn run_crushing_analyzer(
    receiver: ModuleReceiver,
    alarm_sender: ModuleSender,
    db_sender: ModuleSender,
) {
    let analyzer = CrushingAnalyzer::new(receiver, alarm_sender, db_sender);
    analyzer.run().await;
}
