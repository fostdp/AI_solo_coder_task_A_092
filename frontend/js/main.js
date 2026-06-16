class WatermillApp {
    constructor() {
        this.simulator = null;
        this.particles = null;
        this.charts = null;
        this.shockwave = null;

        this.currentDevice = 'mill-001';
        this.wheelSpeed = 25;
        this.pestleMass = 25;
        this.grainHardness = 0.8;
        this.initialParticleSize = 5.0;
        this.currentParticleSize = 5.0;
        this.currentEfficiency = 0;
        this.impactCount = 0;
        this.isPlaying = true;
        this.showParticles = true;

        this.apiBaseUrl = 'http://localhost:8080/api';
        this.useApi = false;

        this.init();
    }

    init() {
        this.simulator = new WatermillSimulator('viewerCanvas');
        this.charts = new DataCharts();

        this.shockwave = new ShockwaveEffect(
            this.simulator.scene,
            new THREE.Vector3(0, 0.3, 0)
        );

        this.particles = new GrainParticleSystem(this.simulator.scene, {
            x: 0, y: 0.3, z: 0
        });

        this.setupCallbacks();
        this.setupEventListeners();
        this.startDataLoop();
        this.startUpdateLoop();
    }

    setupCallbacks() {
        this.simulator.onPounding = (impactEnergy, force) => {
            this.onPounding(impactEnergy, force);
        };

        this.simulator.onUpdate = (state) => {
            this.onSimulationUpdate(state);
        };
    }

    setupEventListeners() {
        const deviceSelect = document.getElementById('deviceSelect');
        deviceSelect.addEventListener('change', (e) => {
            this.currentDevice = e.target.value;
            this.resetSimulation();
            this.loadDeviceData();
        });

        const speedSlider = document.getElementById('speedSlider');
        const speedValue = document.getElementById('speedValue');
        speedSlider.addEventListener('input', (e) => {
            this.wheelSpeed = parseFloat(e.target.value);
            speedValue.textContent = `${this.wheelSpeed} RPM`;
            this.simulator.setSpeed(this.wheelSpeed);
        });

        const massSlider = document.getElementById('massSlider');
        const massValue = document.getElementById('massValue');
        massSlider.addEventListener('input', (e) => {
            this.pestleMass = parseFloat(e.target.value);
            massValue.textContent = `${this.pestleMass} kg`;
            this.simulator.setPestleMass(this.pestleMass);
            this.charts.updateHeatmapForHardness(this.grainHardness);
        });

        const hardnessSlider = document.getElementById('hardnessSlider');
        const hardnessValue = document.getElementById('hardnessValue');
        hardnessSlider.addEventListener('input', (e) => {
            this.grainHardness = parseFloat(e.target.value);
            hardnessValue.textContent = this.grainHardness.toFixed(2);
            this.charts.updateHeatmapForHardness(this.grainHardness);
        });

        document.getElementById('applyParamsBtn').addEventListener('click', () => {
            this.applyParameters();
        });

        document.getElementById('resetSimBtn').addEventListener('click', () => {
            this.resetSimulation();
        });

        document.getElementById('playPauseBtn').addEventListener('click', () => {
            this.togglePlay();
        });

        document.getElementById('resetViewBtn').addEventListener('click', () => {
            this.simulator.resetView();
        });

        document.getElementById('toggleParticlesBtn').addEventListener('click', (e) => {
            this.toggleParticles();
            e.currentTarget.classList.toggle('active');
        });

        window.addEventListener('resize', () => {
            this.onResize();
        });
    }

    onPounding(impactEnergy, force) {
        if (this.showParticles && this.particles) {
            this.particles.triggerPounding(impactEnergy, force);
        }

        if (this.shockwave) {
            this.shockwave.trigger();
        }

        this.impactCount++;
        this.charts.recordImpact(force);

        this.checkAlerts(force);
    }

    onSimulationUpdate(state) {
        document.getElementById('speedDisplay').textContent = state.wheelSpeed.toFixed(1);
        document.getElementById('displacementDisplay').textContent = state.pestlePosition.toFixed(3);

        const forceDisplay = state.isPounding
            ? (this.pestleMass * 9.81 * 5).toFixed(0)
            : (this.pestleMass * 9.81).toFixed(0);
        document.getElementById('forceDisplay').textContent = forceDisplay;

        document.getElementById('impactsDisplay').textContent = this.impactCount;
    }

    startDataLoop() {
        setInterval(() => {
            if (!this.isPlaying) return;

            if (this.particles) {
                this.currentParticleSize = this.particles.getAverageSize();
                const reductionRatio = this.particles.getReductionRatio();
                this.currentEfficiency = this.calculateEfficiency(reductionRatio);
            }

            document.getElementById('particleDisplay').textContent = this.currentParticleSize.toFixed(2);
            document.getElementById('efficiencyDisplay').textContent = (this.currentEfficiency * 100).toFixed(1);

            const force = this.pestleMass * 9.81;
            this.charts.addDataPoint(
                this.wheelSpeed,
                force,
                this.currentParticleSize,
                this.currentEfficiency
            );
        }, 1000);
    }

    startUpdateLoop() {
        const animate = () => {
            const deltaTime = 1 / 60;

            if (this.particles && this.showParticles) {
                this.particles.update(deltaTime);
            }

            if (this.shockwave) {
                this.shockwave.update(deltaTime);
            }

            requestAnimationFrame(animate);
        };

        animate();
    }

    calculateEfficiency(reductionRatio) {
        const speedFactor = Math.exp(-Math.pow((this.wheelSpeed - 28) / 20, 2));
        const massFactor = Math.exp(-Math.pow((this.pestleMass - 30) / 20, 2));
        const hardnessFactor = 0.5 + this.grainHardness * 0.5;

        const baseEfficiency = reductionRatio * speedFactor * massFactor * hardnessFactor;
        return Math.min(1, Math.max(0, baseEfficiency));
    }

    applyParameters() {
        if (this.useApi) {
            fetch(`${this.apiBaseUrl}/simulation/params`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({
                    device_id: this.currentDevice,
                    cam_radius: 0.3,
                    cam_eccentricity: 0.15,
                    pestle_mass: this.pestleMass,
                    pestle_length: 1.2,
                    grain_initial_size: this.initialParticleSize,
                    grain_hardness: this.grainHardness
                })
            }).catch(err => console.warn('API not available:', err));
        }

        this.addAlert('info', '参数已更新', `转速: ${this.wheelSpeed} RPM, 质量: ${this.pestleMass} kg`);
    }

    resetSimulation() {
        this.impactCount = 0;
        this.currentParticleSize = this.initialParticleSize;
        this.currentEfficiency = 0;

        if (this.particles) {
            this.particles.reset();
        }

        this.charts.reset();

        this.simulator.time = 0;
        this.simulator.camAngle = 0;

        document.getElementById('impactsDisplay').textContent = '0';
        document.getElementById('particleDisplay').textContent = this.initialParticleSize.toFixed(2);
        document.getElementById('efficiencyDisplay').textContent = '0';

        this.addAlert('info', '仿真已重置', '水碓仿真系统已重置');
    }

    togglePlay() {
        this.isPlaying = this.simulator.togglePlay();
        document.getElementById('playIcon').textContent = this.isPlaying ? '⏸' : '▶';
    }

    toggleParticles() {
        this.showParticles = !this.showParticles;
        if (this.particles) {
            this.particles.setActive(this.showParticles);
        }
    }

    checkAlerts(force) {
        if (this.wheelSpeed > 55) {
            this.addAlert('warning', '水轮超速', `当前转速: ${this.wheelSpeed.toFixed(1)} RPM`);
        }

        if (this.currentEfficiency > 0 && this.currentEfficiency < 0.2 && this.impactCount > 20) {
            this.addAlert('warning', '效率过低', `当前效率: ${(this.currentEfficiency * 100).toFixed(1)}%`);
        }
    }

    addAlert(severity, title, message) {
        const alertList = document.getElementById('alertList');
        const noAlerts = alertList.querySelector('.no-alerts');
        if (noAlerts) {
            noAlerts.remove();
        }

        const time = new Date().toLocaleTimeString('zh-CN');

        const alertItem = document.createElement('div');
        alertItem.className = `alert-item ${severity}`;
        alertItem.innerHTML = `
            <div class="alert-time">${time}</div>
            <div class="alert-title">${title}</div>
            <div class="alert-msg">${message}</div>
        `;

        alertList.insertBefore(alertItem, alertList.firstChild);

        const items = alertList.querySelectorAll('.alert-item');
        if (items.length > 20) {
            for (let i = 20; i < items.length; i++) {
                items[i].remove();
            }
        }

        setTimeout(() => {
            if (alertItem.parentNode) {
                alertItem.style.opacity = '0';
                alertItem.style.transition = 'opacity 0.5s';
                setTimeout(() => alertItem.remove(), 500);
            }
        }, 10000);
    }

    loadDeviceData() {
        if (this.useApi) {
            fetch(`${this.apiBaseUrl}/simulation/params?device_id=${this.currentDevice}`)
                .then(res => res.json())
                .then(data => {
                    if (data.success && data.data) {
                        const params = data.data;
                        this.pestleMass = params.pestle_mass;
                        this.grainHardness = params.grain_hardness;
                        this.initialParticleSize = params.grain_initial_size;

                        document.getElementById('massSlider').value = params.pestle_mass;
                        document.getElementById('massValue').textContent = `${params.pestle_mass} kg`;
                        document.getElementById('hardnessSlider').value = params.grain_hardness;
                        document.getElementById('hardnessValue').textContent = params.grain_hardness.toFixed(2);

                        this.simulator.setPestleMass(params.pestle_mass);
                        this.charts.updateHeatmapForHardness(params.grain_hardness);
                    }
                })
                .catch(err => console.warn('Failed to load device data:', err));
        }
    }

    onResize() {
        if (this.charts) {
            this.charts.resizeHeatmap();
            this.charts.drawHeatmap();
        }
    }
}

document.addEventListener('DOMContentLoaded', () => {
    window.app = new WatermillApp();
});
