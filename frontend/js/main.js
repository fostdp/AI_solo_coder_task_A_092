const API_BASE_URL = 'http://localhost:8080';
const USE_API = false;

let simulator;
let efficiencyPanel;

document.addEventListener('DOMContentLoaded', () => {
    simulator = new WatermillSimulator();
    efficiencyPanel = new EfficiencyPanel(simulator, API_BASE_URL, USE_API);

    document.getElementById('playPauseBtn')?.addEventListener('click', () => {
        const isPlaying = simulator.togglePlay();
        const playIcon = document.getElementById('playIcon');
        if (playIcon) {
            playIcon.textContent = isPlaying ? '⏸' : '▶';
        }
    });

    document.getElementById('toggleParticlesBtn')?.addEventListener('click', () => {
        const showParticles = simulator.toggleParticles();
        const btn = document.getElementById('toggleParticlesBtn');
        if (btn) {
            btn.classList.toggle('active', showParticles);
        }
    });

    document.getElementById('resetViewBtn')?.addEventListener('click', () => {
        simulator.resetView();
    });

    const analyzeBtn = document.getElementById('analyzeBtn') || document.createElement('button');
    if (!document.getElementById('analyzeBtn')) {
        analyzeBtn.id = 'analyzeBtn';
        analyzeBtn.className = 'btn btn-primary';
        analyzeBtn.innerHTML = '<i class="fas fa-chart-line"></i> 效率分析';
        analyzeBtn.style.marginTop = '10px';
        const sidebar = document.querySelector('.sidebar');
        if (sidebar) {
            const panels = sidebar.querySelectorAll('.panel');
            if (panels.length > 1) {
                panels[1].appendChild(analyzeBtn);
            }
        }
    }
    analyzeBtn.addEventListener('click', async () => {
        await runEfficiencyAnalysis();
    });

    setupKeyboardControls();
    console.log('Watermill simulation initialized with modular architecture');
    console.log('3D Rendering: water_hammer_3d.js | Efficiency Panel: efficiency_panel.js');
});

function setupKeyboardControls() {
    document.addEventListener('keydown', (e) => {
        switch(e.code) {
            case 'Space':
                e.preventDefault();
                document.getElementById('playBtn')?.click();
                break;
            case 'KeyR':
                if (e.ctrlKey || e.metaKey) {
                    e.preventDefault();
                    document.getElementById('resetBtn')?.click();
                }
                break;
            case 'KeyP':
                document.getElementById('particleBtn')?.click();
                break;
            case 'KeyV':
                document.getElementById('viewBtn')?.click();
                break;
            case 'ArrowUp':
                e.preventDefault();
                adjustSpeed(5);
                break;
            case 'ArrowDown':
                e.preventDefault();
                adjustSpeed(-5);
                break;
        }
    });
}

function adjustSpeed(delta) {
    const slider = document.getElementById('speedSlider');
    if (slider) {
        const newValue = Math.min(80, Math.max(5, parseFloat(slider.value) + delta));
        slider.value = newValue;
        slider.dispatchEvent(new Event('input'));
    }
}

async function runEfficiencyAnalysis() {
    const btn = document.getElementById('analyzeBtn');
    if (!btn) return;
    const originalText = btn.innerHTML;
    btn.innerHTML = '<i class="fas fa-spinner fa-spin"></i> 分析中...';
    btn.disabled = true;

    try {
        const result = await efficiencyPanel.runEfficiencyAnalysis(
            [10, 60],
            [15, 40],
            10
        );

        if (result && result.efficiency_matrix) {
            showAnalysisResult(result);
        }
    } catch (e) {
        console.error('Analysis failed:', e);
        alert('效率分析失败');
    } finally {
        btn.innerHTML = originalText;
        btn.disabled = false;
    }
}

function drawSimpleHeatmap(container, result) {
    const matrix = result.efficiency_matrix;
    const steps = matrix.length;
    const cellSize = Math.min(30, 350 / steps);

    let html = '<div style="display: flex; flex-direction: column; align-items: center; gap: 8px;">';
    html += '<div style="display: flex; align-items: center; gap: 10px;">';
    html += `<span style="font-size: 11px; color: #888;">${result.speed_values[0].toFixed(0)}</span>`;
    html += '<div style="display: grid; gap: 1px; background: #333; padding: 1px;">';

    for (let i = 0; i < steps; i++) {
        html += '<div style="display: flex; gap: 1px;">';
        for (let j = 0; j < steps; j++) {
            const eff = matrix[i][j];
            const hue = 120 * eff;
            const isOptimal = result.speed_values[i] === result.optimal_speed &&
                             result.mass_values[j] === result.optimal_mass;
            const border = isOptimal ? '2px solid #fff' : 'none';
            html += `<div style="width: ${cellSize}px; height: ${cellSize}px; background: hsl(${hue}, 70%, 50%); border: ${border};"></div>`;
        }
        html += '</div>';
    }

    html += '</div>';
    html += `<span style="font-size: 11px; color: #888;">${result.speed_values[steps-1].toFixed(0)}</span>`;
    html += '</div>';
    html += '<div style="display: flex; justify-content: space-between; width: 100%; padding: 0 30px;">';
    html += `<span style="font-size: 11px; color: #888;">质量 ${result.mass_values[0].toFixed(0)}kg</span>`;
    html += `<span style="font-size: 11px; color: #888;">${result.mass_values[steps-1].toFixed(0)}kg</span>`;
    html += '</div>';
    html += '<div style="display: flex; align-items: center; gap: 8px; margin-top: 5px;">';
    html += '<span style="font-size: 11px; color: #888;">效率:</span>';
    html += '<div style="width: 150px; height: 10px; background: linear-gradient(to right, hsl(0,70%,50%), hsl(60,70%,50%), hsl(120,70%,50%));"></div>';
    html += '<span style="font-size: 11px; color: #888;">100%</span>';
    html += '</div>';
    html += '</div>';

    container.innerHTML = html;
}

function showAnalysisResult(result) {
    const modal = document.createElement('div');
    modal.className = 'modal-overlay';
    modal.innerHTML = `
        <div class="modal-content">
            <div class="modal-header">
                <h3>Efficiency Analysis Result</h3>
                <button class="modal-close" onclick="this.closest('.modal-overlay').remove()">&times;</button>
            </div>
            <div class="modal-body">
                <div class="analysis-summary">
                    <div class="summary-item">
                        <span class="label">Optimal Speed:</span>
                        <span class="value">${result.optimal_speed.toFixed(1)} RPM</span>
                    </div>
                    <div class="summary-item">
                        <span class="label">Optimal Mass:</span>
                        <span class="value">${result.optimal_mass.toFixed(1)} kg</span>
                    </div>
                    <div class="summary-item">
                        <span class="label">Max Efficiency:</span>
                        <span class="value highlight">${(result.max_efficiency * 100).toFixed(1)}%</span>
                    </div>
                </div>
                <div id="efficiency-heatmap"></div>
                <button class="btn-apply" id="applyOptimalBtn">
                    <i class="fas fa-check"></i> Apply Optimal Parameters
                </button>
            </div>
        </div>
    `;

    document.body.appendChild(modal);

    modal.querySelector('#applyOptimalBtn').addEventListener('click', () => {
        document.getElementById('speedSlider').value = result.optimal_speed;
        document.getElementById('speedSlider').dispatchEvent(new Event('input'));
        document.getElementById('massSlider').value = result.optimal_mass;
        document.getElementById('massSlider').dispatchEvent(new Event('input'));
        efficiencyPanel.applyParameters();
        modal.remove();
        efficiencyPanel.addAlert(
            'Optimal Parameters Applied',
            `Speed: ${result.optimal_speed.toFixed(1)} RPM, Mass: ${result.optimal_mass.toFixed(1)} kg`,
            'info'
        );
    });

    const heatmapDiv = document.getElementById('efficiency-heatmap');
    if (heatmapDiv) {
        drawSimpleHeatmap(heatmapDiv, result);
    }
}

window.addEventListener('load', () => {
    const style = document.createElement('style');
    style.textContent = `
        .modal-overlay {
            position: fixed;
            top: 0; left: 0; right: 0; bottom: 0;
            background: rgba(0, 0, 0, 0.8);
            display: flex;
            align-items: center;
            justify-content: center;
            z-index: 2000;
        }
        .modal-content {
            background: #1e1e2e;
            border-radius: 12px;
            padding: 24px;
            max-width: 600px;
            width: 90%;
            border: 1px solid #444;
        }
        .modal-header {
            display: flex;
            justify-content: space-between;
            align-items: center;
            margin-bottom: 20px;
            border-bottom: 1px solid #444;
            padding-bottom: 12px;
        }
        .modal-header h3 {
            margin: 0;
            color: #e94560;
        }
        .modal-close {
            background: none;
            border: none;
            color: #888;
            font-size: 24px;
            cursor: pointer;
        }
        .modal-close:hover { color: #fff; }
        .analysis-summary {
            display: grid;
            grid-template-columns: repeat(3, 1fr);
            gap: 16px;
            margin-bottom: 20px;
        }
        .summary-item {
            background: #2a2a3e;
            padding: 12px;
            border-radius: 8px;
            text-align: center;
        }
        .summary-item .label {
            display: block;
            color: #888;
            font-size: 12px;
            margin-bottom: 4px;
        }
        .summary-item .value {
            display: block;
            color: #fff;
            font-size: 18px;
            font-weight: bold;
        }
        .summary-item .value.highlight {
            color: #4ade80;
        }
        .btn-apply {
            width: 100%;
            padding: 12px;
            background: linear-gradient(135deg, #667eea, #764ba2);
            color: white;
            border: none;
            border-radius: 8px;
            cursor: pointer;
            font-size: 14px;
            font-weight: 600;
            margin-top: 16px;
        }
        .btn-apply:hover { opacity: 0.9; }
        #efficiency-heatmap {
            height: 350px;
            margin-bottom: 16px;
        }
    `;
    document.head.appendChild(style);
});
