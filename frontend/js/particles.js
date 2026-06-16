class GrainParticleSystem {
    constructor(scene, position = { x: 0, y: 0.3, z: 0 }) {
        this.scene = scene;
        this.position = position;

        this.maxParticles = 2000;
        this.activeParticleCount = 0;
        this.active = true;

        this.grainColor = new THREE.Color(0xD4A574);
        this.powderColor = new THREE.Color(0xF5DEB3);
        this.flourColor = new THREE.Color(0xFAF0E6);

        this.particleSizeInitial = 0.05;
        this.particleSizeMin = 0.005;
        this.averageSize = 5.0;
        this.initialSize = 5.0;

        this.reductionRatio = 0;

        this.mortarRadius = 0.3;
        this.mortarHeight = 0.3;

        this.gravity = -9.81;
        this.bounceFactor = 0.4;
        this.friction = 0.95;

        this.grainCount = 0;
        this.powderCount = 0;

        this.init();
    }

    init() {
        this.particleGroup = new THREE.Group();
        this.scene.add(this.particleGroup);

        this.createGPUParticleSystem();
        this.createInitialGrains(150);
        this.createDustParticles(80);
    }

    createGPUParticleSystem() {
        this.geometry = new THREE.BufferGeometry();

        this.positions = new Float32Array(this.maxParticles * 3);
        this.colors = new Float32Array(this.maxParticles * 3);
        this.sizes = new Float32Array(this.maxParticles);
        this.opacities = new Float32Array(this.maxParticles);
        this.velocities = new Float32Array(this.maxParticles * 3);
        this.types = new Float32Array(this.maxParticles);
        this.lifetimes = new Float32Array(this.maxParticles);
        this.ages = new Float32Array(this.maxParticles);
        this.baseOpacities = new Float32Array(this.maxParticles);
        this.drifts = new Float32Array(this.maxParticles);
        this.activeFlags = new Uint8Array(this.maxParticles);

        this.geometry.setAttribute('position', new THREE.BufferAttribute(this.positions, 3));
        this.geometry.setAttribute('color', new THREE.BufferAttribute(this.colors, 3));
        this.geometry.setAttribute('size', new THREE.BufferAttribute(this.sizes, 1));
        this.geometry.setAttribute('opacity', new THREE.BufferAttribute(this.opacities, 1));

        this.material = new THREE.ShaderMaterial({
            uniforms: {
                pointTexture: { value: this.createCircleTexture() }
            },
            vertexShader: `
                attribute float size;
                attribute float opacity;
                varying vec3 vColor;
                varying float vOpacity;
                void main() {
                    vColor = color;
                    vOpacity = opacity;
                    vec4 mvPosition = modelViewMatrix * vec4(position, 1.0);
                    gl_PointSize = size * (300.0 / -mvPosition.z);
                    gl_Position = projectionMatrix * mvPosition;
                }
            `,
            fragmentShader: `
                uniform sampler2D pointTexture;
                varying vec3 vColor;
                varying float vOpacity;
                void main() {
                    vec4 texColor = texture2D(pointTexture, gl_PointCoord);
                    if (texColor.a < 0.1) discard;
                    gl_FragColor = vec4(vColor, vOpacity * texColor.a);
                }
            `,
            transparent: true,
            vertexColors: true,
            depthWrite: false,
            blending: THREE.NormalBlending
        });

        this.particleSystem = new THREE.Points(this.geometry, this.material);
        this.particleSystem.frustumCulled = false;
        this.particleGroup.add(this.particleSystem);

        this.particleSystem.visible = this.active;
    }

    createCircleTexture() {
        const canvas = document.createElement('canvas');
        canvas.width = 64;
        canvas.height = 64;
        const ctx = canvas.getContext('2d');

        const gradient = ctx.createRadialGradient(32, 32, 0, 32, 32, 32);
        gradient.addColorStop(0, 'rgba(255, 255, 255, 1)');
        gradient.addColorStop(0.7, 'rgba(255, 255, 255, 0.8)');
        gradient.addColorStop(1, 'rgba(255, 255, 255, 0)');

        ctx.fillStyle = gradient;
        ctx.fillRect(0, 0, 64, 64);

        const texture = new THREE.CanvasTexture(canvas);
        texture.needsUpdate = true;
        return texture;
    }

    findInactiveIndex() {
        for (let i = 0; i < this.maxParticles; i++) {
            if (!this.activeFlags[i]) {
                return i;
            }
        }
        return -1;
    }

    createParticle(options) {
        const index = this.findInactiveIndex();
        if (index === -1) return -1;

        const pos = options.position;
        const color = options.color;
        const velocity = options.velocity || new THREE.Vector3();

        this.positions[index * 3] = pos.x;
        this.positions[index * 3 + 1] = pos.y;
        this.positions[index * 3 + 2] = pos.z;

        this.colors[index * 3] = color.r;
        this.colors[index * 3 + 1] = color.g;
        this.colors[index * 3 + 2] = color.b;

        this.sizes[index] = options.size;
        this.opacities[index] = options.opacity || 1.0;
        this.baseOpacities[index] = options.opacity || 1.0;

        this.velocities[index * 3] = velocity.x;
        this.velocities[index * 3 + 1] = velocity.y;
        this.velocities[index * 3 + 2] = velocity.z;

        this.types[index] = options.type || 0;
        this.lifetimes[index] = options.lifetime || -1;
        this.ages[index] = 0;
        this.drifts[index] = options.drift || 0;
        this.activeFlags[index] = 1;

        if (options.type === 0) {
            this.grainCount++;
        } else {
            this.powderCount++;
        }

        this.activeParticleCount++;
        return index;
    }

    removeParticle(index) {
        if (!this.activeFlags[index]) return;

        if (this.types[index] === 0) {
            this.grainCount--;
        } else {
            this.powderCount--;
        }

        this.activeFlags[index] = 0;
        this.opacities[index] = 0;
        this.positions[index * 3 + 1] = -1000;
        this.activeParticleCount--;
    }

    createInitialGrains(count) {
        for (let i = 0; i < count; i++) {
            const angle = Math.random() * Math.PI * 2;
            const radius = Math.random() * this.mortarRadius * 0.8;
            const size = this.particleSizeInitial * (0.8 + Math.random() * 0.4);

            const color = this.grainColor.clone();
            color.offsetHSL(Math.random() * 0.05 - 0.025, 0, Math.random() * 0.2 - 0.1);

            this.createParticle({
                position: {
                    x: this.position.x + Math.cos(angle) * radius,
                    y: this.position.y + Math.random() * 0.1,
                    z: this.position.z + Math.sin(angle) * radius
                },
                color: color,
                size: size * 60,
                opacity: 1.0,
                type: 0,
                lifetime: -1,
                velocity: new THREE.Vector3(
                    (Math.random() - 0.5) * 0.5,
                    0,
                    (Math.random() - 0.5) * 0.5
                )
            });
        }
    }

    createDustParticles(count) {
        for (let i = 0; i < count; i++) {
            const angle = Math.random() * Math.PI * 2;
            const radius = Math.random() * this.mortarRadius * 0.6;
            const size = this.particleSizeMin * (0.5 + Math.random());

            this.createParticle({
                position: {
                    x: this.position.x + Math.cos(angle) * radius,
                    y: this.position.y + 0.05 + Math.random() * 0.1,
                    z: this.position.z + Math.sin(angle) * radius
                },
                color: this.powderColor,
                size: size * 40,
                opacity: 0.3,
                type: 1,
                lifetime: -1,
                drift: Math.random() * 0.5,
                velocity: new THREE.Vector3(
                    (Math.random() - 0.5) * 0.2,
                    0,
                    (Math.random() - 0.5) * 0.2
                )
            });
        }
    }

    triggerPounding(impactEnergy, force) {
        if (!this.active) return;

        const impactIntensity = Math.min(1, impactEnergy / 500);

        this.createImpactDust(impactIntensity);
        this.breakGrains(impactIntensity, force);
        this.shakeParticles(impactIntensity);
    }

    createImpactDust(intensity) {
        const count = Math.floor(30 + intensity * 80);

        for (let i = 0; i < count; i++) {
            const angle = Math.random() * Math.PI * 2;
            const velocity = (1 + Math.random() * 2) * intensity;
            const size = this.particleSizeMin * (0.3 + Math.random() * 0.5);

            this.createParticle({
                position: {
                    x: this.position.x,
                    y: this.position.y + 0.1,
                    z: this.position.z
                },
                color: this.flourColor,
                size: size * 35,
                opacity: 0.6,
                type: 1,
                lifetime: 2 + Math.random() * 2,
                drift: Math.random() * 0.3,
                velocity: new THREE.Vector3(
                    Math.cos(angle) * velocity * 0.5,
                    velocity * (0.5 + Math.random() * 0.5),
                    Math.sin(angle) * velocity * 0.5
                )
            });
        }
    }

    breakGrains(intensity, force) {
        const grainsToBreak = Math.floor(this.grainCount * intensity * 0.3);
        const breakCount = Math.min(grainsToBreak, 25);

        const activeGrains = [];
        for (let i = 0; i < this.maxParticles; i++) {
            if (this.activeFlags[i] && this.types[i] === 0) {
                activeGrains.push(i);
            }
        }

        const shuffled = activeGrains.sort(() => Math.random() - 0.5);
        const toBreak = shuffled.slice(0, breakCount);

        toBreak.forEach(index => {
            const position = new THREE.Vector3(
                this.positions[index * 3],
                this.positions[index * 3 + 1],
                this.positions[index * 3 + 2]
            );
            const size = this.sizes[index] / 60;

            this.removeParticle(index);
            this.createGrainFragments(position, size, force);
        });

        const totalParticles = this.grainCount + this.powderCount;
        if (totalParticles > 0) {
            this.reductionRatio = 1 - (this.grainCount / 150);
            this.averageSize = this.initialSize * (1 - this.reductionRatio * 0.8);
        }
    }

    createGrainFragments(position, grainSize, force) {
        const fragmentCount = 4 + Math.floor(Math.random() * 4);

        for (let i = 0; i < fragmentCount; i++) {
            const sizeRatio = 0.2 + Math.random() * 0.4;
            const fragmentSize = grainSize * sizeRatio;

            const color = new THREE.Color().lerpColors(
                this.grainColor,
                this.powderColor,
                0.3 + Math.random() * 0.4
            );

            const isPowder = fragmentSize < this.particleSizeInitial * 0.3;

            const angle = Math.random() * Math.PI * 2;
            const velocity = 0.5 + Math.random() * 2;

            this.createParticle({
                position: {
                    x: position.x,
                    y: position.y,
                    z: position.z
                },
                color: color,
                size: fragmentSize * (isPowder ? 35 : 55),
                opacity: isPowder ? 0.7 : 1.0,
                type: isPowder ? 1 : 0,
                lifetime: isPowder ? 3 + Math.random() * 2 : 10,
                drift: isPowder ? Math.random() * 0.3 : 0,
                velocity: new THREE.Vector3(
                    Math.cos(angle) * velocity,
                    velocity * (0.5 + Math.random()),
                    Math.sin(angle) * velocity
                )
            });
        }
    }

    shakeParticles(intensity) {
        for (let i = 0; i < this.maxParticles; i++) {
            if (this.activeFlags[i] && this.types[i] === 0) {
                this.velocities[i * 3] += (Math.random() - 0.5) * intensity * 2;
                this.velocities[i * 3 + 2] += (Math.random() - 0.5) * intensity * 2;
            }
        }
    }

    update(deltaTime) {
        if (!this.active) return;

        const groundY = this.position.y + 0.02;

        for (let i = 0; i < this.maxParticles; i++) {
            if (!this.activeFlags[i]) continue;

            const isPowder = this.types[i] === 1;
            const size = this.sizes[i] / (isPowder ? 40 : 60);

            this.velocities[i * 3 + 1] += this.gravity * deltaTime * 2;

            this.positions[i * 3] += this.velocities[i * 3] * deltaTime;
            this.positions[i * 3 + 1] += this.velocities[i * 3 + 1] * deltaTime;
            this.positions[i * 3 + 2] += this.velocities[i * 3 + 2] * deltaTime;

            if (isPowder) {
                this.velocities[i * 3] += (Math.random() - 0.5) * this.drifts[i] * deltaTime;
                this.velocities[i * 3 + 2] += (Math.random() - 0.5) * this.drifts[i] * deltaTime;
                this.velocities[i * 3] *= 0.99;
                this.velocities[i * 3 + 1] *= 0.99;
                this.velocities[i * 3 + 2] *= 0.99;
            } else {
                this.velocities[i * 3] *= this.friction;
                this.velocities[i * 3 + 2] *= this.friction;
            }

            if (this.positions[i * 3 + 1] < groundY + size * 0.5) {
                this.positions[i * 3 + 1] = groundY + size * 0.5;

                if (this.velocities[i * 3 + 1] < -0.1) {
                    this.velocities[i * 3 + 1] = -this.velocities[i * 3 + 1] * this.bounceFactor;
                } else {
                    this.velocities[i * 3 + 1] = 0;
                }
            }

            const dx = this.positions[i * 3] - this.position.x;
            const dz = this.positions[i * 3 + 2] - this.position.z;
            const dist = Math.sqrt(dx * dx + dz * dz);

            if (dist > this.mortarRadius * 0.9) {
                const normalX = dx / dist;
                const normalZ = dz / dist;

                const dot = this.velocities[i * 3] * normalX + this.velocities[i * 3 + 2] * normalZ;
                if (dot > 0) {
                    this.velocities[i * 3] -= 2 * dot * normalX * 0.5;
                    this.velocities[i * 3 + 2] -= 2 * dot * normalZ * 0.5;
                }

                this.positions[i * 3] = this.position.x + normalX * this.mortarRadius * 0.9;
                this.positions[i * 3 + 2] = this.position.z + normalZ * this.mortarRadius * 0.9;
            }

            if (this.lifetimes[i] > 0) {
                this.ages[i] += deltaTime;

                if (isPowder && this.baseOpacities[i] > 0) {
                    const fadeStart = this.lifetimes[i] * 0.5;
                    if (this.ages[i] > fadeStart) {
                        const fadeProgress = (this.ages[i] - fadeStart) / (this.lifetimes[i] - fadeStart);
                        this.opacities[i] = this.baseOpacities[i] * (1 - fadeProgress);
                    }
                }

                if (this.ages[i] >= this.lifetimes[i] && isPowder) {
                    this.removeParticle(i);
                    continue;
                }
            }
        }

        this.geometry.attributes.position.needsUpdate = true;
        this.geometry.attributes.color.needsUpdate = true;
        this.geometry.attributes.size.needsUpdate = true;
        this.geometry.attributes.opacity.needsUpdate = true;
    }

    reset() {
        for (let i = 0; i < this.maxParticles; i++) {
            this.removeParticle(i);
        }

        this.grainCount = 0;
        this.powderCount = 0;
        this.activeParticleCount = 0;
        this.averageSize = this.initialSize;
        this.reductionRatio = 0;

        this.createInitialGrains(150);
        this.createDustParticles(80);
    }

    setActive(active) {
        this.active = active;
        if (this.particleSystem) {
            this.particleSystem.visible = active;
        }
    }

    getReductionRatio() {
        return this.reductionRatio;
    }

    getAverageSize() {
        return this.averageSize;
    }

    getGrainCount() {
        return this.grainCount;
    }

    getPowderCount() {
        return this.powderCount;
    }

    setMortarPosition(x, y, z) {
        this.position = { x, y, z };
    }
}

class ShockwaveEffect {
    constructor(scene, position) {
        this.scene = scene;
        this.position = position || new THREE.Vector3(0, 0.3, 0);
        this.active = false;

        this.waveGeometry = new THREE.RingGeometry(0.1, 0.15, 32);
        this.waveMaterial = new THREE.MeshBasicMaterial({
            color: 0xffffff,
            transparent: true,
            opacity: 0,
            side: THREE.DoubleSide
        });

        this.wave = new THREE.Mesh(this.waveGeometry, this.waveMaterial);
        this.wave.rotation.x = -Math.PI / 2;
        this.wave.position.copy(this.position);
        this.wave.position.y += 0.05;

        this.scene.add(this.wave);

        this.animationTime = 0;
        this.duration = 0.5;
    }

    trigger() {
        this.active = true;
        this.animationTime = 0;
        this.wave.scale.setScalar(1);
        this.waveMaterial.opacity = 0.6;
    }

    update(deltaTime) {
        if (!this.active) return;

        this.animationTime += deltaTime;

        const progress = this.animationTime / this.duration;

        if (progress >= 1) {
            this.active = false;
            this.waveMaterial.opacity = 0;
            return;
        }

        const scale = 1 + progress * 4;
        this.wave.scale.setScalar(scale);

        this.waveMaterial.opacity = 0.6 * (1 - progress);
    }

    setPosition(position) {
        this.position.copy(position);
        this.wave.position.copy(position);
        this.wave.position.y += 0.05;
    }
}
