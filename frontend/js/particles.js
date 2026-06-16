class GrainParticleSystem {
    constructor(scene, position = { x: 0, y: 0.3, z: 0 }) {
        this.scene = scene;
        this.position = position;

        this.particles = [];
        this.maxParticles = 300;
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

        this.grainMeshes = [];
        this.powderMeshes = [];

        this.init();
    }

    init() {
        this.particleGroup = new THREE.Group();
        this.scene.add(this.particleGroup);

        this.createInitialGrains(80);
        this.createDustParticles(50);
    }

    createInitialGrains(count) {
        const grainGeometry = new THREE.SphereGeometry(1, 8, 6);

        for (let i = 0; i < count; i++) {
            const material = new THREE.MeshStandardMaterial({
                color: this.grainColor.clone().offsetHSL(Math.random() * 0.05 - 0.025, 0, Math.random() * 0.2 - 0.1),
                roughness: 0.7,
                metalness: 0.1
            });

            const grain = new THREE.Mesh(grainGeometry, material);

            const size = this.particleSizeInitial * (0.8 + Math.random() * 0.4);
            grain.scale.set(size * 0.8, size * 1.5, size * 0.8);

            const angle = Math.random() * Math.PI * 2;
            const radius = Math.random() * this.mortarRadius * 0.8;
            grain.position.set(
                this.position.x + Math.cos(angle) * radius,
                this.position.y + Math.random() * 0.1,
                this.position.z + Math.sin(angle) * radius
            );

            grain.rotation.set(
                Math.random() * Math.PI,
                Math.random() * Math.PI,
                Math.random() * Math.PI
            );

            grain.castShadow = true;
            grain.receiveShadow = true;

            grain.userData = {
                velocity: new THREE.Vector3(
                    (Math.random() - 0.5) * 0.5,
                    0,
                    (Math.random() - 0.5) * 0.5
                ),
                size: size,
                isGrain: true,
                isPowder: false
            };

            this.particleGroup.add(grain);
            this.grainMeshes.push(grain);
            this.particles.push(grain);
        }
    }

    createDustParticles(count) {
        const dustGeometry = new THREE.SphereGeometry(1, 4, 4);

        for (let i = 0; i < count; i++) {
            const material = new THREE.MeshBasicMaterial({
                color: this.powderColor,
                transparent: true,
                opacity: 0.3
            });

            const dust = new THREE.Mesh(dustGeometry, material);

            const size = this.particleSizeMin * (0.5 + Math.random());
            dust.scale.setScalar(size);

            const angle = Math.random() * Math.PI * 2;
            const radius = Math.random() * this.mortarRadius * 0.6;
            dust.position.set(
                this.position.x + Math.cos(angle) * radius,
                this.position.y + 0.05 + Math.random() * 0.1,
                this.position.z + Math.sin(angle) * radius
            );

            dust.userData = {
                velocity: new THREE.Vector3(
                    (Math.random() - 0.5) * 0.2,
                    0,
                    (Math.random() - 0.5) * 0.2
                ),
                size: size,
                isGrain: false,
                isPowder: true,
                baseOpacity: 0.3,
                drift: Math.random() * 0.5
            };

            this.particleGroup.add(dust);
            this.powderMeshes.push(dust);
            this.particles.push(dust);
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
        const count = Math.floor(20 + intensity * 40);

        for (let i = 0; i < count; i++) {
            if (this.powderMeshes.length >= this.maxParticles) break;

            const material = new THREE.MeshBasicMaterial({
                color: this.flourColor,
                transparent: true,
                opacity: 0.6
            });

            const geometry = new THREE.SphereGeometry(1, 4, 4);
            const dust = new THREE.Mesh(geometry, material);

            const size = this.particleSizeMin * (0.3 + Math.random() * 0.5);
            dust.scale.setScalar(size);

            dust.position.copy(this.position);
            dust.position.y += 0.1;

            const angle = Math.random() * Math.PI * 2;
            const velocity = (1 + Math.random() * 2) * intensity;
            dust.userData = {
                velocity: new THREE.Vector3(
                    Math.cos(angle) * velocity * 0.5,
                    velocity * (0.5 + Math.random() * 0.5),
                    Math.sin(angle) * velocity * 0.5
                ),
                size: size,
                isGrain: false,
                isPowder: true,
                baseOpacity: 0.6,
                drift: Math.random() * 0.3,
                lifetime: 2 + Math.random() * 2,
                age: 0
            };

            this.particleGroup.add(dust);
            this.powderMeshes.push(dust);
            this.particles.push(dust);
        }
    }

    breakGrains(intensity, force) {
        const grainsToBreak = Math.floor(this.grainMeshes.length * intensity * 0.3);
        const breakCount = Math.min(grainsToBreak, 15);

        const shuffled = [...this.grainMeshes].sort(() => Math.random() - 0.5);
        const toBreak = shuffled.slice(0, breakCount);

        toBreak.forEach(grain => {
            const index = this.grainMeshes.indexOf(grain);
            if (index > -1) {
                this.grainMeshes.splice(index, 1);
            }

            const grainIndex = this.particles.indexOf(grain);
            if (grainIndex > -1) {
                this.particles.splice(grainIndex, 1);
            }

            this.createGrainFragments(grain, force);

            this.particleGroup.remove(grain);
            grain.geometry.dispose();
            grain.material.dispose();
        });

        const totalGrains = this.grainMeshes.length + this.powderMeshes.length;
        if (totalGrains > 0) {
            this.reductionRatio = 1 - (this.grainMeshes.length / 80);
            this.averageSize = this.initialSize * (1 - this.reductionRatio * 0.8);
        }
    }

    createGrainFragments(grain, force) {
        const fragmentCount = 4 + Math.floor(Math.random() * 4);
        const grainSize = grain.userData.size;

        for (let i = 0; i < fragmentCount; i++) {
            const sizeRatio = 0.2 + Math.random() * 0.4;
            const fragmentSize = grainSize * sizeRatio;

            const color = new THREE.Color().lerpColors(
                this.grainColor,
                this.powderColor,
                0.3 + Math.random() * 0.4
            );

            const isPowder = fragmentSize < this.particleSizeInitial * 0.3;

            const material = isPowder
                ? new THREE.MeshBasicMaterial({
                    color: color,
                    transparent: true,
                    opacity: 0.7
                })
                : new THREE.MeshStandardMaterial({
                    color: color,
                    roughness: 0.8,
                    metalness: 0.1
                });

            const geometry = isPowder
                ? new THREE.SphereGeometry(1, 4, 4)
                : new THREE.SphereGeometry(1, 6, 5);

            const fragment = new THREE.Mesh(geometry, material);
            fragment.scale.setScalar(fragmentSize);
            fragment.position.copy(grain.position);

            const angle = Math.random() * Math.PI * 2;
            const velocity = 0.5 + Math.random() * 2;
            fragment.userData = {
                velocity: new THREE.Vector3(
                    Math.cos(angle) * velocity,
                    velocity * (0.5 + Math.random()),
                    Math.sin(angle) * velocity
                ),
                size: fragmentSize,
                isGrain: !isPowder,
                isPowder: isPowder,
                baseOpacity: 0.7,
                lifetime: isPowder ? 3 + Math.random() * 2 : 10,
                age: 0
            };

            if (!isPowder) {
                fragment.castShadow = true;
            }

            this.particleGroup.add(fragment);

            if (isPowder) {
                this.powderMeshes.push(fragment);
            } else {
                this.grainMeshes.push(fragment);
            }
            this.particles.push(fragment);
        }
    }

    shakeParticles(intensity) {
        this.grainMeshes.forEach(grain => {
            if (grain.userData.velocity) {
                grain.userData.velocity.x += (Math.random() - 0.5) * intensity * 2;
                grain.userData.velocity.z += (Math.random() - 0.5) * intensity * 2;
            }
        });
    }

    update(deltaTime) {
        if (!this.active) return;

        for (let i = this.particles.length - 1; i >= 0; i--) {
            const particle = this.particles[i];
            const data = particle.userData;

            if (data.velocity) {
                data.velocity.y += this.gravity * deltaTime * 2;
                particle.position.addScaledVector(data.velocity, deltaTime);

                if (data.isPowder) {
                    data.velocity.x += (Math.random() - 0.5) * data.drift * deltaTime;
                    data.velocity.z += (Math.random() - 0.5) * data.drift * deltaTime;
                    data.velocity.multiplyScalar(0.99);
                } else {
                    data.velocity.x *= this.friction;
                    data.velocity.z *= this.friction;
                }

                const groundY = this.position.y + 0.02;
                if (particle.position.y < groundY + data.size * 0.5) {
                    particle.position.y = groundY + data.size * 0.5;

                    if (data.velocity.y < -0.1) {
                        data.velocity.y = -data.velocity.y * this.bounceFactor;
                    } else {
                        data.velocity.y = 0;
                    }
                }

                const dx = particle.position.x - this.position.x;
                const dz = particle.position.z - this.position.z;
                const dist = Math.sqrt(dx * dx + dz * dz);

                if (dist > this.mortarRadius * 0.9) {
                    const normalX = dx / dist;
                    const normalZ = dz / dist;

                    const dot = data.velocity.x * normalX + data.velocity.z * normalZ;
                    if (dot > 0) {
                        data.velocity.x -= 2 * dot * normalX * 0.5;
                        data.velocity.z -= 2 * dot * normalZ * 0.5;
                    }

                    particle.position.x = this.position.x + normalX * this.mortarRadius * 0.9;
                    particle.position.z = this.position.z + normalZ * this.mortarRadius * 0.9;
                }

                if (data.lifetime !== undefined) {
                    data.age += deltaTime;

                    if (data.isPowder && data.baseOpacity !== undefined) {
                        const fadeStart = data.lifetime * 0.5;
                        if (data.age > fadeStart) {
                            const fadeProgress = (data.age - fadeStart) / (data.lifetime - fadeStart);
                            particle.material.opacity = data.baseOpacity * (1 - fadeProgress);
                        }
                    }

                    if (data.age >= data.lifetime && data.isPowder) {
                        this.removeParticle(i);
                        continue;
                    }
                }

                if (!data.isPowder) {
                    particle.rotation.x += data.velocity.x * deltaTime * 5;
                    particle.rotation.z += data.velocity.z * deltaTime * 5;
                }
            }
        }

        if (this.powderMeshes.length > 100) {
            const toRemove = this.powderMeshes.length - 100;
            for (let i = 0; i < toRemove; i++) {
                const dust = this.powderMeshes.shift();
                if (dust) {
                    const idx = this.particles.indexOf(dust);
                    if (idx > -1) {
                        this.particles.splice(idx, 1);
                    }
                    this.particleGroup.remove(dust);
                    dust.geometry.dispose();
                    dust.material.dispose();
                }
            }
        }
    }

    removeParticle(index) {
        const particle = this.particles[index];
        this.particles.splice(index, 1);

        const grainIndex = this.grainMeshes.indexOf(particle);
        if (grainIndex > -1) {
            this.grainMeshes.splice(grainIndex, 1);
        }

        const powderIndex = this.powderMeshes.indexOf(particle);
        if (powderIndex > -1) {
            this.powderMeshes.splice(powderIndex, 1);
        }

        this.particleGroup.remove(particle);
        particle.geometry.dispose();
        particle.material.dispose();
    }

    reset() {
        while (this.particles.length > 0) {
            const particle = this.particles.pop();
            this.particleGroup.remove(particle);
            particle.geometry.dispose();
            particle.material.dispose();
        }

        this.grainMeshes = [];
        this.powderMeshes = [];
        this.averageSize = this.initialSize;
        this.reductionRatio = 0;

        this.createInitialGrains(80);
        this.createDustParticles(50);
    }

    setActive(active) {
        this.active = active;
        this.particleGroup.visible = active;
    }

    getReductionRatio() {
        return this.reductionRatio;
    }

    getAverageSize() {
        return this.averageSize;
    }

    getGrainCount() {
        return this.grainMeshes.length;
    }

    getPowderCount() {
        return this.powderMeshes.length;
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
