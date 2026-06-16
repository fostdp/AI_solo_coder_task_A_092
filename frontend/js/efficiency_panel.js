class EfficiencyPanel {
    constructor(watermillSimulator, apiBaseUrl, useApi) {
        this.simulator = watermillSimulator;
        this.apiBaseUrl = apiBaseUrl;
        this.useApi = useApi;

        this.efficiencyData = [];
        this.impactHistory = [];
        this.alerts = [];

        this.speedHistory = [];
        this.forceHistory = [];
        this.efficiencyHistory = [];
        this.sizeHistory = [];
        this.maxDataPoints = 100;

        this.currentSpeed = 25;
        this.currentMoisture = 0.12;
        this.currentMass = 25;

        this.init();
    }

    init() {
        this.setupEventListeners();
        this.setupCallbacks();
        this.setupDataCollection();

        this.charts = new DataCharts();

        this.updateParameterDisplays();
    }

    setupEventListeners() {
        document.getElementById('speedSlider')?.addEventListener('input', (e) => {
            this.currentSpeed = parseFloat(e.target.value);
            document.getElementById('speedValue').textContent = this.currentSpeed.toFixed(1) + ' RPM';
            this.simulator.setSpeed(this.currentSpeed);
        });

        const hardnessSlider = document.getElementById('hardnessSlider');
        if (hardnessSlider) {
            hardnessSlider.addEventListener('input', (e) => {
                this.currentMoisture = parseFloat(e.target.value) * 0.15;
                document.getElementById('hardnessValue').textContent = (parseFloat(e.target.value)).toFixed(2);
                this.applyParameters();
            });
        }

        document.getElementById('massSlider')?.addEventListener('input', (e) => {
            this.currentMass = parseFloat(e.target.value);
            document.getElementById('massValue').textContent = this.currentMass.toFixed(1) + ' kg';
            this.simulator.setPestleMass(this.currentMass);
            this.applyParameters();
        });

        document.getElementById('resetSimBtn')?.addEventListener('click', () => {
            this.resetSimulation();
        });

        document.getElementById('applyParamsBtn')?.addEventListener('click', () => {
            this.applyParameters();
        });
    }

    setupCallbacks() {
        this.simulator.onPounding = (impactEnergy, force) => {
            this.recordImpact(impactEnergy, force);
            this.simulator.triggerPoundingEffects(impactEnergy, force);
            this.checkAlerts(impactEnergy, force);
        };

        this.simulator.onUpdate = (state) => {
            this.updateRealTimeDisplay(state);
        };
    }

    setupDataCollection() {
        setInterval(() => {
            this.collectData();
        }, 1000);
    }

    collectData() {
        const now = Date.now();
        const particleSystem = this.simulator.getParticleSystem();

        const avgSize = particleSystem ? particleSystem.getAverageSize() : 5.0;
        const reductionRatio = particleSystem ? particleSystem.getReductionRatio() : 0;
        const efficiency = this.calculateEfficiency();

        this.speedHistory.push({ x: now, y: this.currentSpeed });
        this.forceHistory.push({ x: now, y: this.lastForce || 0 });
        this.efficiencyHistory.push({ x: now, y: efficiency });
        this.sizeHistory.push({ x: now, y: avgSize });

        if (this.speedHistory.length > this.maxDataPoints) {
            this.speedHistory.shift();
            this.forceHistory.shift();
            this.efficiencyHistory.shift();
            this.sizeHistory.shift();
        }

        this.charts?.updateCharts();

        if (this.useApi) {
            this.sendSensorReading(avgSize, efficiency);
        }
    }

    recordImpact(impactEnergy, force) {
        this.lastForce = force;
        this.lastImpactEnergy = impactEnergy;

        this.impactHistory.push({
            time: Date.now(),
            energy: impactEnergy,
            force: force
        });

        if (this.impactHistory.length > 100) {
            this.impactHistory.shift();
        }

        const avgSize = this.simulator.getParticleSystem()?.getAverageSize() || 5.0;
        const reductionRatio = this.simulator.getParticleSystem()?.getReductionRatio() || 0;
        const efficiency = this.calculateEfficiency();

        const impactsEl = document.getElementById('impactsDisplay');
        if (impactsEl) {
            const currentImpacts = parseInt(impactsEl.textContent) || 0;
            impactsEl.textContent = currentImpacts + 1;
        }
        const efficiencyEl = document.getElementById('efficiencyDisplay');
        if (efficiencyEl) {
            efficiencyEl.textContent = (efficiency * 100).toFixed(1);
        }

        this.charts?.recordImpact(force);
    }

    calculateEfficiency() {
        const particleSystem = this.simulator.getParticleSystem();
        if (!particleSystem) return 0;

        const reductionRatio = particleSystem.getReductionRatio();
        const theoreticalEnergy = 100 * reductionRatio;
        const totalEnergy = this.impactHistory.reduce((sum, i) => sum + i.energy, 0);

        if (totalEnergy > 0) {
            return Math.min(0.95, theoreticalEnergy / totalEnergy);
        }
        return 0;
    }

    updateRealTimeDisplay(state) {
        document.getElementById('speedDisplay') && (
            document.getElementById('speedDisplay').textContent = state.wheelSpeed.toFixed(1)
        );
        document.getElementById('displacementDisplay') && (
            document.getElementById('displacementDisplay').textContent = (state.pestlePosition * 100).toFixed(1)
        );
        document.getElementById('forceDisplay') && (
            document.getElementById('forceDisplay').textContent = state.pestleVelocity.toFixed(3)
        );
        document.getElementById('efficiencyDisplay') && (
            document.getElementById('efficiencyDisplay').textContent = (this.calculateEfficiency() * 100).toFixed(1)
        );
    }

    checkAlerts(impactEnergy, force) {
        if (this.currentSpeed > 55) {
            this.addAlert('Overspeed Warning', `Water wheel speed ${this.currentSpeed.toFixed(1)} RPM exceeds safe limit`, 'warning');
        }

        const efficiency = this.calculateEfficiency();
        if (efficiency < 0.2 && this.impactHistory.length > 10) {
            this.addAlert('Low Efficiency', `Crushing efficiency ${(efficiency * 100).toFixed(1)}% below optimal`, 'warning');
        }
    }

    addAlert(title, message, type = 'info') {
        const alertItem = document.createElement('div');
        alertItem.className = `alert-item alert-${type}`;
        alertItem.innerHTML = `
            <div class="alert-header">
                <span class="alert-title">${title}</span>
                <span class="alert-time">${new Date().toLocaleTimeString()}</span>
            </div>
            <div class="alert-message">${message}</div>
        `;

        const alertList = document.getElementById('alertList');
        if (alertList) {
            alertList.insertBefore(alertItem, alertList.firstChild);

            setTimeout(() => {
                alertItem.style.opacity = '0';
                setTimeout(() => alertItem.remove(), 300);
            }, 10000);
        }
    }

    updateParameterDisplays() {
        const speedSlider = document.getElementById('speedSlider');
        const massSlider = document.getElementById('massSlider');
        const hardnessSlider = document.getElementById('hardnessSlider');

        if (speedSlider) {
            speedSlider.value = this.currentSpeed;
            document.getElementById('speedValue').textContent = this.currentSpeed.toFixed(1) + ' RPM';
        }
        if (massSlider) {
            massSlider.value = this.currentMass;
            document.getElementById('massValue').textContent = this.currentMass.toFixed(1) + ' kg';
        }
        if (hardnessSlider) {
            const hardnessVal = this.currentMoisture / 0.15;
            hardnessSlider.value = hardnessVal;
            document.getElementById('hardnessValue').textContent = hardnessVal.toFixed(2);
        }
    }

    async applyParameters() {
        if (!this.useApi) return;

        const params = {
            device_id: 'mill-001',
            cam_radius: 0.3,
            cam_eccentricity: 0.15,
            pestle_mass: this.currentMass,
            pestle_length: 1.2,
            grain_initial_size: 5.0,
            grain_hardness: 0.8,
            moisture_content: this.currentMoisture,
            buffer_spring_stiffness: 8000.0,
            buffer_spring_preload: 0.02,
            buffer_spring_max_compression: 0.05,
            updated_at: new Date().toISOString()
        };

        try {
            const response = await fetch(`${this.apiBaseUrl}/api/simulation/params`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify(params)
            });

            if (response.ok) {
                this.addAlert('Parameters Updated', 'Simulation parameters applied successfully', 'info');
            }
        } catch (e) {
            console.warn('Failed to update parameters via API:', e);
        }
    }

    async sendSensorReading(avgSize, efficiency) {
        if (!this.useApi) return;

        const reading = {
            timestamp: new Date().toISOString(),
            device_id: 'mill-001',
            water_wheel_speed: this.currentSpeed,
            pestle_displacement: this.simulator.pestlePosition,
            pounding_force: this.lastForce || 0,
            grain_particle_size: avgSize,
            temperature: 25.0 + Math.random() * 2,
            vibration: 0.5 + Math.random() * 0.2,
            moisture_content: this.currentMoisture
        };

        try {
            await fetch(`${this.apiBaseUrl}/api/sensor/ingest`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify(reading)
            });
        } catch (e) {
            console.warn('Failed to send sensor reading:', e);
        }
    }

    async resetSimulation() {
        this.simulator.reset();

        this.impactHistory = [];
        this.speedHistory = [];
        this.forceHistory = [];
        this.efficiencyHistory = [];
        this.sizeHistory = [];

        const impactsEl = document.getElementById('impactsDisplay');
        if (impactsEl) impactsEl.textContent = '0';
        const efficiencyEl = document.getElementById('efficiencyDisplay');
        if (efficiencyEl) efficiencyEl.textContent = '0';
        this.charts?.reset();

        if (this.useApi) {
            try {
                await fetch(`${this.apiBaseUrl}/api/simulation/reset`, {
                    method: 'POST',
                    headers: { 'Content-Type': 'application/json' },
                    body: JSON.stringify({ device_id: 'mill-001' })
                });
            } catch (e) {
                console.warn('Failed to reset via API:', e);
            }
        }

        this.addAlert('Simulation Reset', 'All simulation state has been reset', 'info');
    }

    getEfficiencyData() {
        return {
            impactCount: this.impactHistory.length,
            totalEnergy: this.impactHistory.reduce((sum, i) => sum + i.energy, 0),
            efficiency: this.calculateEfficiency(),
            averageSize: this.simulator.getParticleSystem()?.getAverageSize() || 5.0,
            reductionRatio: this.simulator.getParticleSystem()?.getReductionRatio() || 0,
            grainCount: this.simulator.getParticleSystem()?.getGrainCount() || 0,
            powderCount: this.simulator.getParticleSystem()?.getPowderCount() || 0
        };
    }

    async runEfficiencyAnalysis(speedRange, massRange, steps) {
        if (!this.useApi) {
            return this.simulateEfficiencyMatrix(speedRange, massRange, steps);
        }

        try {
            const response = await fetch(`${this.apiBaseUrl}/api/efficiency/analyze`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({
                    device_id: 'mill-001',
                    wheel_speed_range: speedRange,
                    pestle_mass_range: massRange,
                    steps: steps
                })
            });
            const data = await response.json();
            return data.data;
        } catch (e) {
            console.warn('Failed to run analysis via API:', e);
            return this.simulateEfficiencyMatrix(speedRange, massRange, steps);
        }
    }

    simulateEfficiencyMatrix(speedRange, massRange, steps) {
        const speedValues = [];
        const massValues = [];
        const efficiencyMatrix = [];

        for (let i = 0; i < steps; i++) {
            speedValues.push(speedRange[0] + (speedRange[1] - speedRange[0]) * (i / (steps - 1)));
            massValues.push(massRange[0] + (massRange[1] - massRange[0]) * (i / (steps - 1)));
        }

        for (let i = 0; i < steps; i++) {
            const row = [];
            for (let j = 0; j < steps; j++) {
                const speed = speedValues[i];
                const mass = massValues[j];
                const centerSpeed = (speedRange[0] + speedRange[1]) / 2;
                const centerMass = (massRange[0] + massRange[1]) / 2;

                const speedFactor = Math.exp(-Math.pow((speed - centerSpeed) / 15, 2));
                const massFactor = Math.exp(-Math.pow((mass - centerMass) / 10, 2));
                const baseEfficiency = 0.75 * speedFactor * massFactor;
                const noise = (Math.random() - 0.5) * 0.1;

                row.push(Math.max(0, Math.min(0.95, baseEfficiency + noise)));
            }
            efficiencyMatrix.push(row);
        }

        let maxEff = 0;
        let bestSpeedIdx = 0;
        let bestMassIdx = 0;

        for (let i = 0; i < steps; i++) {
            for (let j = 0; j < steps; j++) {
                if (efficiencyMatrix[i][j] > maxEff) {
                    maxEff = efficiencyMatrix[i][j];
                    bestSpeedIdx = i;
                    bestMassIdx = j;
                }
            }
        }

        return {
            optimal_speed: speedValues[bestSpeedIdx],
            optimal_mass: massValues[bestMassIdx],
            max_efficiency: maxEff,
            efficiency_matrix: efficiencyMatrix,
            speed_values: speedValues,
            mass_values: massValues
        };
    }
}
