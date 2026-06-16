class DataCharts {
    constructor() {
        this.maxDataPoints = 60;
        this.forceData = [];
        this.speedData = [];
        this.particleData = [];
        this.efficiencyData = [];
        this.timeLabels = [];

        this.impactCount = 0;
        this.totalForce = 0;
        this.currentEfficiency = 0;
        this.currentParticleSize = 5.0;

        this.initCharts();
        this.initHeatmap();
    }

    initCharts() {
        const chartOptions = {
            responsive: true,
            maintainAspectRatio: false,
            animation: {
                duration: 300
            },
            plugins: {
                legend: {
                    labels: {
                        color: '#a0a0a0',
                        font: { size: 11 }
                    }
                }
            },
            scales: {
                x: {
                    grid: {
                        color: 'rgba(255,255,255,0.05)'
                    },
                    ticks: {
                        color: '#888',
                        font: { size: 10 },
                        maxTicksLimit: 8
                    }
                },
                y: {
                    grid: {
                        color: 'rgba(255,255,255,0.05)'
                    },
                    ticks: {
                        color: '#888',
                        font: { size: 10 }
                    }
                }
            }
        };

        const forceCtx = document.getElementById('forceChart').getContext('2d');
        this.forceChart = new Chart(forceCtx, {
            type: 'line',
            data: {
                labels: [],
                datasets: [
                    {
                        label: '水轮转速 (RPM)',
                        data: [],
                        borderColor: '#4ecdc4',
                        backgroundColor: 'rgba(78, 205, 196, 0.1)',
                        borderWidth: 2,
                        fill: false,
                        tension: 0.4,
                        pointRadius: 0,
                        yAxisID: 'y'
                    },
                    {
                        label: '舂捣力度 (N)',
                        data: [],
                        borderColor: '#e94560',
                        backgroundColor: 'rgba(233, 69, 96, 0.1)',
                        borderWidth: 2,
                        fill: true,
                        tension: 0.3,
                        pointRadius: 0,
                        yAxisID: 'y1'
                    }
                ]
            },
            options: {
                ...chartOptions,
                scales: {
                    ...chartOptions.scales,
                    y: {
                        type: 'linear',
                        display: true,
                        position: 'left',
                        grid: { color: 'rgba(255,255,255,0.05)' },
                        ticks: { color: '#4ecdc4', font: { size: 10 } },
                        title: {
                            display: true,
                            text: '转速 (RPM)',
                            color: '#4ecdc4'
                        }
                    },
                    y1: {
                        type: 'linear',
                        display: true,
                        position: 'right',
                        grid: { drawOnChartArea: false },
                        ticks: { color: '#e94560', font: { size: 10 } },
                        title: {
                            display: true,
                            text: '力度 (N)',
                            color: '#e94560'
                        }
                    },
                    x: chartOptions.scales.x
                }
            }
        });

        const particleCtx = document.getElementById('particleChart').getContext('2d');
        this.particleChart = new Chart(particleCtx, {
            type: 'line',
            data: {
                labels: [],
                datasets: [
                    {
                        label: '谷物粒度 (mm)',
                        data: [],
                        borderColor: '#ffc107',
                        backgroundColor: 'rgba(255, 193, 7, 0.2)',
                        borderWidth: 2,
                        fill: true,
                        tension: 0.4,
                        pointRadius: 0
                    },
                    {
                        label: '粉碎比 (%)',
                        data: [],
                        borderColor: '#9c27b0',
                        backgroundColor: 'rgba(156, 39, 176, 0.1)',
                        borderWidth: 2,
                        fill: false,
                        tension: 0.4,
                        pointRadius: 0,
                        yAxisID: 'y1'
                    }
                ]
            },
            options: {
                ...chartOptions,
                scales: {
                    ...chartOptions.scales,
                    y: {
                        ...chartOptions.scales.y,
                        min: 0,
                        ticks: { color: '#ffc107', font: { size: 10 } },
                        title: {
                            display: true,
                            text: '粒度 (mm)',
                            color: '#ffc107'
                        }
                    },
                    y1: {
                        type: 'linear',
                        display: true,
                        position: 'right',
                        grid: { drawOnChartArea: false },
                        min: 0,
                        max: 100,
                        ticks: { color: '#9c27b0', font: { size: 10 } },
                        title: {
                            display: true,
                            text: '粉碎比 (%)',
                            color: '#9c27b0'
                        }
                    },
                    x: chartOptions.scales.x
                }
            }
        });

        const effCtx = document.getElementById('efficiencyChart').getContext('2d');
        this.efficiencyChart = new Chart(effCtx, {
            type: 'bar',
            data: {
                labels: ['粉碎效率', '能量利用率', '产能效率', '粒度均匀度'],
                datasets: [{
                    label: '效率指标 (%)',
                    data: [0, 0, 0, 0],
                    backgroundColor: [
                        'rgba(233, 69, 96, 0.7)',
                        'rgba(78, 205, 196, 0.7)',
                        'rgba(255, 193, 7, 0.7)',
                        'rgba(156, 39, 176, 0.7)'
                    ],
                    borderColor: [
                        '#e94560',
                        '#4ecdc4',
                        '#ffc107',
                        '#9c27b0'
                    ],
                    borderWidth: 2,
                    borderRadius: 4
                }]
            },
            options: {
                ...chartOptions,
                indexAxis: 'y',
                scales: {
                    x: {
                        grid: { color: 'rgba(255,255,255,0.05)' },
                        ticks: { color: '#888', font: { size: 10 } },
                        min: 0,
                        max: 100
                    },
                    y: {
                        grid: { display: false },
                        ticks: { color: '#ccc', font: { size: 11 } }
                    }
                }
            }
        });
    }

    initHeatmap() {
        const canvas = document.getElementById('heatmapCanvas');
        this.heatmapCtx = canvas.getContext('2d');

        this.heatmapSize = 20;
        this.heatmapData = [];
        this.speedLabels = [];
        this.massLabels = [];

        this.maxEfficiency = 0;
        this.optimalSpeed = 0;
        this.optimalMass = 0;

        this.generateHeatmapData();

        const container = document.getElementById('heatmapContainer');
        const resizeObserver = new ResizeObserver(() => {
            this.resizeHeatmap();
        });
        resizeObserver.observe(container);

        this.resizeHeatmap();
        this.drawHeatmap();
    }

    generateHeatmapData() {
        const minSpeed = 5;
        const maxSpeed = 60;
        const minMass = 10;
        const maxMass = 50;

        this.heatmapData = [];
        this.speedLabels = [];
        this.massLabels = [];

        for (let i = 0; i < this.heatmapSize; i++) {
            const speed = minSpeed + (maxSpeed - minSpeed) * (i / (this.heatmapSize - 1));
            this.speedLabels.push(speed.toFixed(0));

            this.heatmapData[i] = [];
            for (let j = 0; j < this.heatmapSize; j++) {
                const mass = minMass + (maxMass - minMass) * (j / (this.heatmapSize - 1));
                if (i === 0) {
                    this.massLabels.push(mass.toFixed(0));
                }

                const efficiency = this.calculateEfficiencyAt(speed, mass);
                this.heatmapData[i][j] = efficiency;

                if (efficiency > this.maxEfficiency) {
                    this.maxEfficiency = efficiency;
                    this.optimalSpeed = speed;
                    this.optimalMass = mass;
                }
            }
        }
    }

    calculateEfficiencyAt(speed, mass) {
        const optimalSpeed = 28;
        const optimalMass = 30;
        const hardnessFactor = 0.8;

        const speedFactor = Math.exp(-Math.pow((speed - optimalSpeed) / 20, 2));
        const massFactor = Math.exp(-Math.pow((mass - optimalMass) / 20, 2));

        let efficiency = speedFactor * massFactor * 100 * hardnessFactor;

        if (speed > 50) {
            efficiency *= 0.8;
        }
        if (mass < 15) {
            efficiency *= 0.7;
        }

        return Math.max(0, Math.min(100, efficiency));
    }

    resizeHeatmap() {
        const container = document.getElementById('heatmapContainer');
        const canvas = document.getElementById('heatmapCanvas');

        const rect = container.getBoundingClientRect();
        canvas.width = rect.width * window.devicePixelRatio;
        canvas.height = rect.height * window.devicePixelRatio;
        canvas.style.width = rect.width + 'px';
        canvas.style.height = rect.height + 'px';

        this.heatmapCtx.scale(window.devicePixelRatio, window.devicePixelRatio);
    }

    drawHeatmap() {
        const canvas = document.getElementById('heatmapCanvas');
        const ctx = this.heatmapCtx;
        const width = canvas.width / window.devicePixelRatio;
        const height = canvas.height / window.devicePixelRatio;

        ctx.clearRect(0, 0, width, height);

        const padding = { top: 30, right: 60, bottom: 30, left: 50 };
        const chartWidth = width - padding.left - padding.right;
        const chartHeight = height - padding.top - padding.bottom;

        const cellWidth = chartWidth / this.heatmapSize;
        const cellHeight = chartHeight / this.heatmapSize;

        for (let i = 0; i < this.heatmapSize; i++) {
            for (let j = 0; j < this.heatmapSize; j++) {
                const value = this.heatmapData[i][j];
                const color = this.getHeatColor(value / 100);

                ctx.fillStyle = color;
                ctx.fillRect(
                    padding.left + j * cellWidth,
                    padding.top + i * cellHeight,
                    cellWidth + 1,
                    cellHeight + 1
                );
            }
        }

        ctx.strokeStyle = 'rgba(255, 255, 255, 0.3)';
        ctx.lineWidth = 2;
        ctx.strokeRect(padding.left, padding.top, chartWidth, chartHeight);

        ctx.fillStyle = '#888';
        ctx.font = '10px sans-serif';
        ctx.textAlign = 'center';

        for (let i = 0; i < this.heatmapSize; i += 4) {
            ctx.fillText(
                this.massLabels[i],
                padding.left + i * cellWidth + cellWidth / 2,
                height - padding.bottom + 15
            );
        }

        ctx.textAlign = 'right';
        for (let i = 0; i < this.heatmapSize; i += 4) {
            ctx.fillText(
                this.speedLabels[i],
                padding.left - 5,
                padding.top + i * cellHeight + cellHeight / 2 + 3
            );
        }

        ctx.fillStyle = '#a0a0a0';
        ctx.font = '11px sans-serif';
        ctx.textAlign = 'center';
        ctx.fillText('碓头质量 (kg)', width / 2, height - 8);

        ctx.save();
        ctx.translate(15, height / 2);
        ctx.rotate(-Math.PI / 2);
        ctx.fillText('水轮转速 (RPM)', 0, 0);
        ctx.restore();

        const barWidth = 15;
        const barX = width - padding.right + 20;
        const barHeight = chartHeight;

        const gradient = ctx.createLinearGradient(0, padding.top, 0, padding.top + barHeight);
        gradient.addColorStop(0, '#e94560');
        gradient.addColorStop(0.5, '#ffc107');
        gradient.addColorStop(1, '#1a1a2e');

        ctx.fillStyle = gradient;
        ctx.fillRect(barX, padding.top, barWidth, barHeight);

        ctx.strokeStyle = 'rgba(255,255,255,0.3)';
        ctx.lineWidth = 1;
        ctx.strokeRect(barX, padding.top, barWidth, barHeight);

        ctx.fillStyle = '#888';
        ctx.font = '9px sans-serif';
        ctx.textAlign = 'left';
        ctx.fillText('100%', barX + barWidth + 5, padding.top + 5);
        ctx.fillText('50%', barX + barWidth + 5, padding.top + barHeight / 2 + 3);
        ctx.fillText('0%', barX + barWidth + 5, padding.top + barHeight);

        const optX = padding.left + ((this.optimalMass - 10) / 40) * chartWidth;
        const optY = padding.top + ((this.optimalSpeed - 5) / 55) * chartHeight;

        ctx.strokeStyle = '#ffffff';
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.arc(optX, optY, 8, 0, Math.PI * 2);
        ctx.stroke();

        ctx.fillStyle = '#ffffff';
        ctx.beginPath();
        ctx.arc(optX, optY, 3, 0, Math.PI * 2);
        ctx.fill();
    }

    getHeatColor(value) {
        value = Math.max(0, Math.min(1, value));

        const r = Math.floor(233 * value + 26 * (1 - value));
        const g = Math.floor(69 * value + 26 * (1 - value));
        const b = Math.floor(96 * value + 46 * (1 - value));

        if (value > 0.5) {
            const t = (value - 0.5) * 2;
            const r2 = Math.floor(233 + (255 - 233) * t);
            const g2 = Math.floor(69 + (193 - 69) * t);
            const b2 = Math.floor(96 + (7 - 96) * t);
            return `rgb(${r2}, ${g2}, ${b2})`;
        }

        return `rgb(${r}, ${g}, ${b})`;
    }

    addDataPoint(speed, force, particleSize, efficiency) {
        const now = new Date();
        const timeStr = now.toLocaleTimeString('zh-CN', { hour12: false });

        this.timeLabels.push(timeStr);
        this.speedData.push(speed);
        this.forceData.push(force);
        this.particleData.push(particleSize);
        this.efficiencyData.push(efficiency);

        if (this.timeLabels.length > this.maxDataPoints) {
            this.timeLabels.shift();
            this.speedData.shift();
            this.forceData.shift();
            this.particleData.shift();
            this.efficiencyData.shift();
        }

        this.currentParticleSize = particleSize;
        this.currentEfficiency = efficiency;

        this.updateCharts();
    }

    updateCharts() {
        this.forceChart.data.labels = this.timeLabels;
        this.forceChart.data.datasets[0].data = this.speedData;
        this.forceChart.data.datasets[1].data = this.forceData;
        this.forceChart.update('none');

        const reductionRatios = this.particleData.map(size => {
            const initial = 5.0;
            return ((initial - size) / initial * 100).toFixed(1);
        });

        this.particleChart.data.labels = this.timeLabels;
        this.particleChart.data.datasets[0].data = this.particleData;
        this.particleChart.data.datasets[1].data = reductionRatios;
        this.particleChart.update('none');

        const energyEff = this.calculateEnergyEfficiency();
        const throughputEff = this.calculateThroughputEfficiency();
        const uniformity = this.calculateUniformity();

        this.efficiencyChart.data.datasets[0].data = [
            this.currentEfficiency * 100,
            energyEff,
            throughputEff,
            uniformity
        ];
        this.efficiencyChart.update('none');
    }

    calculateEnergyEfficiency() {
        if (this.forceData.length === 0) return 0;
        const avgForce = this.forceData.reduce((a, b) => a + b, 0) / this.forceData.length;
        const optimalForce = 800;
        return Math.min(100, (avgForce / optimalForce) * 70 + 20);
    }

    calculateThroughputEfficiency() {
        if (this.speedData.length === 0) return 0;
        const avgSpeed = this.speedData.reduce((a, b) => a + b, 0) / this.speedData.length;
        const optimalSpeed = 30;
        const factor = Math.exp(-Math.pow((avgSpeed - optimalSpeed) / 25, 2));
        return factor * 100;
    }

    calculateUniformity() {
        if (this.particleData.length < 5) return 50;
        const recent = this.particleData.slice(-10);
        const mean = recent.reduce((a, b) => a + b, 0) / recent.length;
        const variance = recent.reduce((sum, val) => sum + Math.pow(val - mean, 2), 0) / recent.length;
        const stdDev = Math.sqrt(variance);
        const cv = stdDev / mean;
        return Math.min(100, Math.max(0, 100 - cv * 100));
    }

    recordImpact(force) {
        this.impactCount++;
        this.totalForce += force;
    }

    getImpactCount() {
        return this.impactCount;
    }

    getAverageForce() {
        if (this.impactCount === 0) return 0;
        return this.totalForce / this.impactCount;
    }

    reset() {
        this.forceData = [];
        this.speedData = [];
        this.particleData = [];
        this.efficiencyData = [];
        this.timeLabels = [];
        this.impactCount = 0;
        this.totalForce = 0;
        this.currentEfficiency = 0;
        this.currentParticleSize = 5.0;
        this.updateCharts();
    }

    updateHeatmapForHardness(hardness) {
        const minSpeed = 5;
        const maxSpeed = 60;
        const minMass = 10;
        const maxMass = 50;

        this.maxEfficiency = 0;

        for (let i = 0; i < this.heatmapSize; i++) {
            const speed = minSpeed + (maxSpeed - minSpeed) * (i / (this.heatmapSize - 1));
            for (let j = 0; j < this.heatmapSize; j++) {
                const mass = minMass + (maxMass - minMass) * (j / (this.heatmapSize - 1));

                const optimalSpeed = 25 + (hardness - 0.5) * 10;
                const optimalMass = 28 + (hardness - 0.5) * 5;

                const speedFactor = Math.exp(-Math.pow((speed - optimalSpeed) / 20, 2));
                const massFactor = Math.exp(-Math.pow((mass - optimalMass) / 20, 2));

                let efficiency = speedFactor * massFactor * 100 * hardness;

                if (speed > 50) efficiency *= 0.8;
                if (mass < 15) efficiency *= 0.7;

                this.heatmapData[i][j] = Math.max(0, Math.min(100, efficiency));

                if (efficiency > this.maxEfficiency) {
                    this.maxEfficiency = efficiency;
                    this.optimalSpeed = speed;
                    this.optimalMass = mass;
                }
            }
        }

        this.drawHeatmap();
    }
}
