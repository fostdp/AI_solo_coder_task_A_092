use std::collections::VecDeque;

use rand::Rng;
use rand_distr::{Distribution, Normal, Weibull};

use crate::models::{EfficiencyMetrics, SensorReading, SimulationParams};

pub struct CrushingAnalyzer {
    params: SimulationParams,
    particle_distribution: ParticleSizeDistribution,
    cumulative_energy: f64,
    impact_count: u32,
    history: VecDeque<EfficiencyMetrics>,
}

impl CrushingAnalyzer {
    pub fn new(params: SimulationParams) -> Self {
        let particle_distribution = ParticleSizeDistribution::new(
            params.grain_initial_size,
            params.grain_hardness,
            params.moisture_content,
        );

        Self {
            params,
            particle_distribution,
            cumulative_energy: 0.0,
            impact_count: 0,
            history: VecDeque::with_capacity(100),
        }
    }

    pub fn params(&self) -> &SimulationParams {
        &self.params
    }

    pub fn set_params(&mut self, params: SimulationParams) {
        self.params = params;
        self.particle_distribution = ParticleSizeDistribution::new(
            params.grain_initial_size,
            params.grain_hardness,
            params.moisture_content,
        );
    }

    pub fn process_impact(&mut self, impact_energy: f64, time_delta: f64) -> CrushingResult {
        self.impact_count += 1;
        self.cumulative_energy += impact_energy;

        let breakage_result = self.particle_distribution.apply_impact(
            impact_energy,
            self.params.pestle_mass,
        );

        let current_avg_size = self.particle_distribution.mean_size();
        let reduction_ratio = self.reduction_ratio();
        let efficiency = self.crushing_efficiency(impact_energy);
        let throughput = self.calculate_throughput(time_delta);
        let energy_consumption = self.cumulative_energy / self.impact_count as f64;

        let metrics = EfficiencyMetrics {
            timestamp: chrono::Utc::now(),
            device_id: self.params.device_id.clone(),
            crushing_efficiency: efficiency,
            energy_consumption,
            throughput,
            particle_size_reduction_ratio: reduction_ratio,
            cumulative_impacts: self.impact_count,
        };

        self.history.push_back(metrics.clone());
        if self.history.len() > 100 {
            self.history.pop_front();
        }

        CrushingResult {
            metrics,
            new_particle_count: breakage_result.new_particle_count,
            size_distribution: self.particle_distribution.size_bins(),
            avg_particle_size: current_avg_size,
        }
    }

    pub fn reduction_ratio(&self) -> f64 {
        let initial = self.params.grain_initial_size;
        let current = self.particle_distribution.mean_size();
        if initial <= 0.0 {
            return 0.0;
        }
        (initial - current) / initial
    }

    pub fn crushing_efficiency(&self, impact_energy: f64) -> f64 {
        if impact_energy <= 0.0 {
            return 0.0;
        }

        let initial_size = self.params.grain_initial_size;
        let current_size = self.particle_distribution.mean_size();
        let size_reduction = initial_size - current_size;

        let bond_work_index = self.bond_work_index();
        let theoretical_energy = self.bond_equation(initial_size, current_size, bond_work_index);

        if theoretical_energy <= 0.0 {
            return 0.0;
        }

        let efficiency = theoretical_energy / impact_energy;
        efficiency.min(1.0).max(0.0)
    }

    fn bond_equation(&self, initial_size: f64, final_size: f64, work_index: f64) -> f64 {
        if initial_size <= 0.0 || final_size <= 0.0 {
            return 0.0;
        }
        let initial_80 = initial_size * 0.8;
        let final_80 = final_size * 0.8;
        work_index * (1.0 / final_80.sqrt() - 1.0 / initial_80.sqrt())
    }

    fn bond_work_index(&self) -> f64 {
        12.0 * self.params.grain_hardness
    }

    pub fn calculate_throughput(&self, time_delta: f64) -> f64 {
        if time_delta <= 0.0 {
            return 0.0;
        }
        let total_mass = self.particle_distribution.total_mass();
        let fine_mass = self.particle_distribution.fine_mass_fraction();
        total_mass * fine_mass / time_delta
    }

    pub fn check_low_efficiency(&self, threshold: f64) -> bool {
        if self.history.len() < 5 {
            return false;
        }

        let recent_efficiency: Vec<f64> = self
            .history
            .iter()
            .rev()
            .take(5)
            .map(|m| m.crushing_efficiency)
            .collect();

        let avg_efficiency: f64 = recent_efficiency.iter().sum::<f64>() / recent_efficiency.len() as f64;
        avg_efficiency < threshold
    }

    pub fn analyze_steady_state(&self, readings: &[SensorReading]) -> SteadyStateAnalysis {
        if readings.len() < 10 {
            return SteadyStateAnalysis::default();
        }

        let avg_force: f64 = readings.iter().map(|r| r.pounding_force).sum::<f64>() / readings.len() as f64;
        let avg_speed: f64 = readings.iter().map(|r| r.water_wheel_speed).sum::<f64>() / readings.len() as f64;
        let avg_size: f64 = readings.iter().map(|r| r.grain_particle_size).sum::<f64>() / readings.len() as f64;

        let force_variance = self.variance(readings.iter().map(|r| r.pounding_force).collect::<Vec<_>>().as_slice(), avg_force);
        let speed_variance = self.variance(readings.iter().map(|r| r.water_wheel_speed).collect::<Vec<_>>().as_slice(), avg_speed);

        SteadyStateAnalysis {
            average_force: avg_force,
            average_speed: avg_speed,
            average_particle_size: avg_size,
            force_variance,
            speed_variance,
            is_steady: force_variance < avg_force * 0.1 && speed_variance < avg_speed * 0.1,
            efficiency_estimate: self.estimate_efficiency(avg_force, avg_speed, avg_size),
        }
    }

    fn variance(&self, values: &[f64], mean: f64) -> f64 {
        if values.is_empty() {
            return 0.0;
        }
        values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64
    }

    fn estimate_efficiency(&self, force: f64, speed: f64, _particle_size: f64) -> f64 {
        let optimal_speed = 25.0;
        let optimal_force = 800.0;

        let speed_factor = (-((speed - optimal_speed) / 15.0).powi(2)).exp();
        let force_factor = if force > optimal_force {
            (-((force - optimal_force) / 400.0).powi(2)).exp()
        } else {
            force / optimal_force
        };

        speed_factor * force_factor * self.params.grain_hardness
    }

    pub fn predict_optimal_conditions(&self) -> OptimalConditions {
        let base_speed = 25.0;
        let base_mass = self.params.pestle_mass;

        let mut max_efficiency = 0.0;
        let mut best_speed = base_speed;
        let mut best_mass = base_mass;

        for speed_factor in &[0.5, 0.75, 1.0, 1.25, 1.5, 2.0] {
            for mass_factor in &[0.5, 0.75, 1.0, 1.25, 1.5, 2.0] {
                let speed = base_speed * speed_factor;
                let mass = base_mass * mass_factor;
                let efficiency = self.estimate_efficiency_at(speed, mass);

                if efficiency > max_efficiency {
                    max_efficiency = efficiency;
                    best_speed = speed;
                    best_mass = mass;
                }
            }
        }

        OptimalConditions {
            optimal_speed: best_speed,
            optimal_mass: best_mass,
            max_efficiency,
            estimated_throughput: self.estimate_throughput(best_speed, best_mass),
        }
    }

    fn estimate_efficiency_at(&self, speed: f64, mass: f64) -> f64 {
        let hardness = self.params.grain_hardness;
        let size = self.params.grain_initial_size;

        let force = mass * 9.81 * 2.0;
        let impact_rate = speed / 60.0;

        let energy_per_impact = 0.5 * force * size * 0.1;
        let total_power = energy_per_impact * impact_rate;

        let optimal_power = 100.0 * hardness;
        let efficiency = (-((total_power - optimal_power) / optimal_power).powi(2)).exp();

        efficiency * hardness
    }

    fn estimate_throughput(&self, speed: f64, mass: f64) -> f64 {
        let impact_rate = speed / 60.0;
        let mass_per_impact = mass * 0.05;
        mass_per_impact * impact_rate * self.params.grain_hardness
    }

    pub fn generate_efficiency_matrix(
        &self,
        speed_range: (f64, f64),
        mass_range: (f64, f64),
        steps: usize,
    ) -> (Vec<f64>, Vec<f64>, Vec<Vec<f64>>) {
        let speed_values: Vec<f64> = (0..steps)
            .map(|i| speed_range.0 + (speed_range.1 - speed_range.0) * i as f64 / (steps - 1).max(1) as f64)
            .collect();

        let mass_values: Vec<f64> = (0..steps)
            .map(|i| mass_range.0 + (mass_range.1 - mass_range.0) * i as f64 / (steps - 1).max(1) as f64)
            .collect();

        let mut matrix = Vec::with_capacity(steps);
        for speed in &speed_values {
            let mut row = Vec::with_capacity(steps);
            for mass in &mass_values {
                row.push(self.estimate_efficiency_at(*speed, *mass));
            }
            matrix.push(row);
        }

        (speed_values, mass_values, matrix)
    }

    pub fn reset(&mut self) {
        self.particle_distribution = ParticleSizeDistribution::new(
            self.params.grain_initial_size,
            self.params.grain_hardness,
            self.params.moisture_content,
        );
        self.cumulative_energy = 0.0;
        self.impact_count = 0;
        self.history.clear();
    }

    pub fn current_particle_size(&self) -> f64 {
        self.particle_distribution.mean_size()
    }
}

#[derive(Debug, Clone)]
pub struct CrushingResult {
    pub metrics: EfficiencyMetrics,
    pub new_particle_count: u32,
    pub size_distribution: Vec<SizeBin>,
    pub avg_particle_size: f64,
}

#[derive(Debug, Clone)]
pub struct SizeBin {
    pub size_min: f64,
    pub size_max: f64,
    pub count: u32,
    pub mass_fraction: f64,
}

#[derive(Debug, Clone, Default)]
pub struct SteadyStateAnalysis {
    pub average_force: f64,
    pub average_speed: f64,
    pub average_particle_size: f64,
    pub force_variance: f64,
    pub speed_variance: f64,
    pub is_steady: bool,
    pub efficiency_estimate: f64,
}

#[derive(Debug, Clone)]
pub struct OptimalConditions {
    pub optimal_speed: f64,
    pub optimal_mass: f64,
    pub max_efficiency: f64,
    pub estimated_throughput: f64,
}

struct ParticleSizeDistribution {
    initial_size: f64,
    hardness: f64,
    moisture_content: f64,
    particles: Vec<Particle>,
    total_initial_mass: f64,
}

#[derive(Debug, Clone)]
struct Particle {
    size: f64,
    mass: f64,
    breakage_probability: f64,
}

impl ParticleSizeDistribution {
    fn new(initial_size: f64, hardness: f64, moisture_content: f64) -> Self {
        let mut rng = rand::thread_rng();
        let normal = Normal::new(initial_size, initial_size * 0.2).unwrap();

        let initial_count = 1000;
        let mut particles = Vec::with_capacity(initial_count);
        let mut total_mass = 0.0;

        for _ in 0..initial_count {
            let size = normal.sample(&mut rng).max(initial_size * 0.5);
            let mass = size.powi(3) * 0.001;
            total_mass += mass;
            particles.push(Particle {
                size,
                mass,
                breakage_probability: 0.0,
            });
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
        let optimal_mc = 0.12;
        if mc <= optimal_mc {
            1.0
        } else {
            let excess_moisture = mc - optimal_mc;
            let correction_factor = (-excess_moisture * 8.0).exp();
            let plasticizing_effect = 1.0 - excess_moisture * 2.5;
            correction_factor.max(0.1) * plasticizing_effect.max(0.1)
        }
    }

    fn apply_impact(&mut self, impact_energy: f64, pestle_mass: f64) -> BreakageResult {
        let mut rng = rand::thread_rng();
        let mut new_particles = Vec::new();
        let mut survived = Vec::new();
        let mut broken_count = 0;

        let moisture_correction = self.calculate_moisture_correction();
        let stress = impact_energy / (pestle_mass * 0.01).max(0.001);
        let weibull = Weibull::new(self.hardness * 500.0, 2.0).unwrap();

        for particle in &self.particles {
            let breakage_prob = weibull.cdf(&stress) 
                * (particle.size / self.initial_size) 
                * moisture_correction;

            if rng.gen_bool(breakage_prob.min(1.0).max(0.0)) {
                broken_count += 1;
                let fragments = self.break_particle(particle, impact_energy, moisture_correction);
                new_particles.extend(fragments);
            } else {
                survived.push(particle.clone());
            }
        }

        self.particles = survived;
        self.particles.extend(new_particles);

        BreakageResult {
            broken_count,
            new_particle_count: broken_count * 3,
        }
    }

    fn break_particle(&self, particle: &Particle, _impact_energy: f64, moisture_correction: f64) -> Vec<Particle> {
        let mut rng = rand::thread_rng();
        let base_fragments = 3 + rng.gen_range(0..3);
        let num_fragments = (base_fragments as f64 * moisture_correction.sqrt()).max(2.0) as usize;
        let mut fragments = Vec::with_capacity(num_fragments);

        let size_scale = (0.4 + rng.gen_range(0.0..0.3)) * moisture_correction.sqrt().max(0.5);
        let fragment_size = particle.size * size_scale;

        let normal = Normal::new(fragment_size, fragment_size * 0.3).unwrap();

        for _ in 0..num_fragments {
            let size = normal.sample(&mut rng).max(particle.size * 0.05);
            let mass = size.powi(3) * 0.001;
            fragments.push(Particle {
                size,
                mass,
                breakage_probability: 0.0,
            });
        }

        fragments
    }

    fn mean_size(&self) -> f64 {
        if self.particles.is_empty() {
            return 0.0;
        }
        let total_mass: f64 = self.particles.iter().map(|p| p.mass).sum();
        if total_mass <= 0.0 {
            return 0.0;
        }
        self.particles.iter().map(|p| p.size * p.mass).sum::<f64>() / total_mass
    }

    fn total_mass(&self) -> f64 {
        self.particles.iter().map(|p| p.mass).sum()
    }

    fn fine_mass_fraction(&self) -> f64 {
        let threshold = self.initial_size * 0.3;
        let fine_mass: f64 = self
            .particles
            .iter()
            .filter(|p| p.size < threshold)
            .map(|p| p.mass)
            .sum();
        let total_mass = self.total_mass();
        if total_mass <= 0.0 {
            0.0
        } else {
            fine_mass / total_mass
        }
    }

    fn size_bins(&self) -> Vec<SizeBin> {
        let min_size = self.particles.iter().map(|p| p.size).fold(f64::INFINITY, f64::min);
        let max_size = self.particles.iter().map(|p| p.size).fold(0.0f64, f64::max);
        let num_bins = 10;
        let bin_size = (max_size - min_size) / num_bins as f64;

        if bin_size <= 0.0 {
            return vec![SizeBin {
                size_min: min_size,
                size_max: max_size,
                count: self.particles.len() as u32,
                mass_fraction: 1.0,
            }];
        }

        let mut bins = Vec::with_capacity(num_bins);
        let total_mass = self.total_mass();

        for i in 0..num_bins {
            let size_min = min_size + i as f64 * bin_size;
            let size_max = size_min + bin_size;

            let bin_particles: Vec<&Particle> = self
                .particles
                .iter()
                .filter(|p| p.size >= size_min && p.size < size_max)
                .collect();

            let bin_mass: f64 = bin_particles.iter().map(|p| p.mass).sum();

            bins.push(SizeBin {
                size_min,
                size_max,
                count: bin_particles.len() as u32,
                mass_fraction: if total_mass > 0.0 {
                    bin_mass / total_mass
                } else {
                    0.0
                },
            });
        }

        bins
    }
}

struct BreakageResult {
    broken_count: u32,
    new_particle_count: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crushing_analyzer() {
        let params = SimulationParams::default();
        let mut analyzer = CrushingAnalyzer::new(params);

        let result = analyzer.process_impact(100.0, 1.0);
        assert!(result.avg_particle_size > 0.0);
        assert!(result.metrics.cumulative_impacts > 0);
    }

    #[test]
    fn test_reduction_ratio() {
        let params = SimulationParams::default();
        let analyzer = CrushingAnalyzer::new(params);

        let ratio = analyzer.reduction_ratio();
        assert!(ratio >= 0.0 && ratio < 1.0);
    }

    #[test]
    fn test_particle_size_distribution() {
        let dist = ParticleSizeDistribution::new(5.0, 0.8);
        let mean = dist.mean_size();
        assert!(mean > 0.0);
        assert!(dist.total_mass() > 0.0);
    }

    #[test]
    fn test_efficiency_matrix() {
        let params = SimulationParams::default();
        let analyzer = CrushingAnalyzer::new(params);

        let (speeds, masses, matrix) = analyzer.generate_efficiency_matrix((10.0, 50.0), (10.0, 50.0), 5);
        assert_eq!(speeds.len(), 5);
        assert_eq!(masses.len(), 5);
        assert_eq!(matrix.len(), 5);
        assert_eq!(matrix[0].len(), 5);
    }
}
