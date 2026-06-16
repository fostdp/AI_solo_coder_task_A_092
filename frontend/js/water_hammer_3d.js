class WatermillSimulator {
    constructor(canvasId = 'viewerCanvas') {
        this.canvas = document.getElementById(canvasId);
        this.container = this.canvas.parentElement;

        this.wheelSpeedRPM = 25;
        this.pestleMass = 25;
        this.camRadius = 0.3;
        this.camEccentricity = 0.15;
        this.pestleLength = 1.2;

        this.isPlaying = true;
        this.showParticles = true;
        this.time = 0;
        this.camAngle = 0;
        this.pestlePosition = 0;
        this.pestleVelocity = 0;
        this.isPounding = false;
        this.impactCount = 0;

        this.onPounding = null;
        this.onUpdate = null;

        this.init();
    }

    init() {
        const rect = this.container.getBoundingClientRect();
        const width = rect.width;
        const height = rect.height;

        this.scene = new THREE.Scene();
        this.scene.background = new THREE.Color(0x1a1a2e);
        this.scene.fog = new THREE.Fog(0x1a1a2e, 10, 30);

        this.camera = new THREE.PerspectiveCamera(50, width / height, 0.1, 1000);
        this.camera.position.set(5, 4, 6);
        this.camera.lookAt(0, 1, 0);

        this.renderer = new THREE.WebGLRenderer({
            canvas: this.canvas,
            antialias: true,
            alpha: true
        });
        this.renderer.setSize(width, height);
        this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
        this.renderer.shadowMap.enabled = true;
        this.renderer.shadowMap.type = THREE.PCFSoftShadowMap;

        const OrbitControls = THREE.OrbitControls || window.OrbitControls;
        if (OrbitControls) {
            this.controls = new OrbitControls(this.camera, this.renderer.domElement);
            this.controls.enableDamping = true;
            this.controls.dampingFactor = 0.05;
            this.controls.minDistance = 2;
            this.controls.maxDistance = 15;
            this.controls.maxPolarAngle = Math.PI / 2.1;
        } else {
            console.warn('OrbitControls not available, using simple camera controls');
            this.controls = null;
        }

        this.setupLights();
        this.createWatermill();
        this.createGround();
        this.createWater();

        this.particleSystem = new GrainParticleSystem(this.scene, { x: 0, y: 0.3, z: 0 });
        this.shockwave = new ShockwaveEffect(this.scene, new THREE.Vector3(0, 0.3, 0));

        window.addEventListener('resize', () => this.onResize());

        this.animate();
    }

    setupLights() {
        const ambientLight = new THREE.AmbientLight(0x404060, 0.5);
        this.scene.add(ambientLight);

        const mainLight = new THREE.DirectionalLight(0xffffff, 0.8);
        mainLight.position.set(5, 10, 5);
        mainLight.castShadow = true;
        mainLight.shadow.mapSize.width = 2048;
        mainLight.shadow.mapSize.height = 2048;
        mainLight.shadow.camera.near = 0.5;
        mainLight.shadow.camera.far = 50;
        mainLight.shadow.camera.left = -10;
        mainLight.shadow.camera.right = 10;
        mainLight.shadow.camera.top = 10;
        mainLight.shadow.camera.bottom = -10;
        this.scene.add(mainLight);

        const fillLight = new THREE.DirectionalLight(0x8888ff, 0.3);
        fillLight.position.set(-5, 5, -5);
        this.scene.add(fillLight);

        const rimLight = new THREE.PointLight(0xe94560, 0.5, 10);
        rimLight.position.set(0, 3, -3);
        this.scene.add(rimLight);
    }

    createWatermill() {
        this.watermillGroup = new THREE.Group();

        this.createFrame();
        this.createWaterWheel();
        this.createCamMechanism();
        this.createPestle();
        this.createMortar();

        this.scene.add(this.watermillGroup);
    }

    createFrame() {
        const frameGroup = new THREE.Group();

        const woodMaterial = new THREE.MeshStandardMaterial({
            color: 0x8B4513,
            roughness: 0.8,
            metalness: 0.1
        });

        const postGeometry = new THREE.BoxGeometry(0.15, 3, 0.15);

        const postPositions = [
            [-1.5, 1.5, -0.5],
            [1.5, 1.5, -0.5],
            [-1.5, 1.5, 0.5],
            [1.5, 1.5, 0.5]
        ];

        postPositions.forEach(pos => {
            const post = new THREE.Mesh(postGeometry, woodMaterial);
            post.position.set(...pos);
            post.castShadow = true;
            post.receiveShadow = true;
            frameGroup.add(post);
        });

        const beamGeometry = new THREE.BoxGeometry(3.2, 0.15, 0.15);
        const topBeam1 = new THREE.Mesh(beamGeometry, woodMaterial);
        topBeam1.position.set(0, 3, -0.5);
        topBeam1.castShadow = true;
        frameGroup.add(topBeam1);

        const topBeam2 = new THREE.Mesh(beamGeometry, woodMaterial);
        topBeam2.position.set(0, 3, 0.5);
        topBeam2.castShadow = true;
        frameGroup.add(topBeam2);

        const crossBeamGeometry = new THREE.BoxGeometry(0.15, 0.15, 1.2);
        const crossBeam = new THREE.Mesh(crossBeamGeometry, woodMaterial);
        crossBeam.position.set(0, 3, 0);
        crossBeam.castShadow = true;
        frameGroup.add(crossBeam);

        const baseGeometry = new THREE.BoxGeometry(4, 0.3, 2);
        const base = new THREE.Mesh(baseGeometry, woodMaterial);
        base.position.set(0, 0.15, 0);
        base.receiveShadow = true;
        base.castShadow = true;
        frameGroup.add(base);

        this.watermillGroup.add(frameGroup);
    }

    createWaterWheel() {
        this.wheelGroup = new THREE.Group();

        const woodMaterial = new THREE.MeshStandardMaterial({
            color: 0xA0522D,
            roughness: 0.7,
            metalness: 0.1
        });

        const hubGeometry = new THREE.CylinderGeometry(0.3, 0.3, 0.4, 16);
        const hub = new THREE.Mesh(hubGeometry, woodMaterial);
        hub.rotation.z = Math.PI / 2;
        hub.castShadow = true;
        this.wheelGroup.add(hub);

        const numBlades = 12;
        const bladeRadius = 1.2;
        const bladeWidth = 0.3;
        const bladeHeight = 0.15;

        this.blades = [];
        for (let i = 0; i < numBlades; i++) {
            const angle = (i / numBlades) * Math.PI * 2;
            const bladeGeometry = new THREE.BoxGeometry(bladeWidth, bladeHeight, 0.5);
            const blade = new THREE.Mesh(bladeGeometry, woodMaterial);

            blade.position.x = Math.cos(angle) * bladeRadius;
            blade.position.y = Math.sin(angle) * bladeRadius;
            blade.rotation.z = angle + Math.PI / 2;
            blade.castShadow = true;

            this.wheelGroup.add(blade);
            this.blades.push(blade);
        }

        const axleGeometry = new THREE.CylinderGeometry(0.1, 0.1, 3, 8);
        const axle = new THREE.Mesh(axleGeometry, woodMaterial);
        axle.rotation.z = Math.PI / 2;
        axle.castShadow = true;
        this.wheelGroup.add(axle);

        this.wheelGroup.position.set(-2.5, 2, 0);
        this.watermillGroup.add(this.wheelGroup);
    }

    createCamMechanism() {
        this.camGroup = new THREE.Group();

        const metalMaterial = new THREE.MeshStandardMaterial({
            color: 0x696969,
            roughness: 0.4,
            metalness: 0.8
        });

        const camShape = new THREE.Shape();
        const baseRadius = this.camRadius * 2;
        const eccentricity = this.camEccentricity * 2;

        for (let i = 0; i <= 64; i++) {
            const angle = (i / 64) * Math.PI * 2;
            const r = baseRadius + eccentricity * Math.cos(angle);
            const x = r * Math.cos(angle);
            const y = r * Math.sin(angle);
            if (i === 0) {
                camShape.moveTo(x, y);
            } else {
                camShape.lineTo(x, y);
            }
        }

        const extrudeSettings = { depth: 0.2, bevelEnabled: false };
        const camGeometry = new THREE.ExtrudeGeometry(camShape, extrudeSettings);
        this.cam = new THREE.Mesh(camGeometry, metalMaterial);
        this.cam.rotation.x = Math.PI / 2;
        this.cam.position.z = -0.1;
        this.cam.castShadow = true;
        this.camGroup.add(this.cam);

        const axleGeometry = new THREE.CylinderGeometry(0.08, 0.08, 2, 8);
        const axle = new THREE.Mesh(axleGeometry, metalMaterial);
        axle.rotation.x = Math.PI / 2;
        axle.castShadow = true;
        this.camGroup.add(axle);

        this.camGroup.position.set(0, 2.5, 0);
        this.watermillGroup.add(this.camGroup);
    }

    createPestle() {
        this.pestleGroup = new THREE.Group();

        const woodMaterial = new THREE.MeshStandardMaterial({
            color: 0x8B4513,
            roughness: 0.8,
            metalness: 0.1
        });

        const stoneMaterial = new THREE.MeshStandardMaterial({
            color: 0x555555,
            roughness: 0.6,
            metalness: 0.2
        });

        const handleGeometry = new THREE.CylinderGeometry(0.08, 0.1, this.pestleLength * 0.7, 12);
        this.handle = new THREE.Mesh(handleGeometry, woodMaterial);
        this.handle.position.y = this.pestleLength * 0.35;
        this.handle.castShadow = true;
        this.pestleGroup.add(this.handle);

        const headHeight = this.pestleLength * 0.3;
        const headGeometry = new THREE.CylinderGeometry(0.2, 0.25, headHeight, 16);
        this.pestleHead = new THREE.Mesh(headGeometry, stoneMaterial);
        this.pestleHead.position.y = -headHeight / 2;
        this.pestleHead.castShadow = true;
        this.pestleGroup.add(this.pestleHead);

        const collarGeometry = new THREE.CylinderGeometry(0.12, 0.12, 0.1, 12);
        const collar = new THREE.Mesh(collarGeometry, stoneMaterial);
        collar.position.y = this.pestleLength * 0.5;
        collar.castShadow = true;
        this.pestleGroup.add(collar);

        this.pestleGroup.position.set(0, 1, 0);
        this.watermillGroup.add(this.pestleGroup);
    }

    createMortar() {
        const stoneMaterial = new THREE.MeshStandardMaterial({
            color: 0x606060,
            roughness: 0.7,
            metalness: 0.1
        });

        const mortarGeometry = new THREE.CylinderGeometry(0.4, 0.5, 0.5, 16);
        const mortar = new THREE.Mesh(mortarGeometry, stoneMaterial);
        mortar.position.set(0, 0.25, 0);
        mortar.receiveShadow = true;
        mortar.castShadow = true;
        this.watermillGroup.add(mortar);

        const bowlGeometry = new THREE.CylinderGeometry(0.3, 0.35, 0.35, 16);
        const bowlMaterial = new THREE.MeshStandardMaterial({
            color: 0x404040,
            roughness: 0.9,
            metalness: 0.0
        });
        const bowl = new THREE.Mesh(bowlGeometry, bowlMaterial);
        bowl.position.set(0, 0.3, 0);
        bowl.scale.y = 0.5;
        this.watermillGroup.add(bowl);
    }

    createGround() {
        const groundGeometry = new THREE.PlaneGeometry(30, 30, 50, 50);
        const groundMaterial = new THREE.MeshStandardMaterial({
            color: 0x3d5c3d,
            roughness: 0.9,
            metalness: 0.0
        });

        const vertices = groundGeometry.attributes.position.array;
        for (let i = 0; i < vertices.length; i += 3) {
            vertices[i + 2] += Math.random() * 0.1 - 0.05;
        }
        groundGeometry.computeVertexNormals();

        const ground = new THREE.Mesh(groundGeometry, groundMaterial);
        ground.rotation.x = -Math.PI / 2;
        ground.position.y = -0.1;
        ground.receiveShadow = true;
        this.scene.add(ground);
    }

    createWater() {
        const waterGeometry = new THREE.PlaneGeometry(8, 3);
        const waterMaterial = new THREE.MeshStandardMaterial({
            color: 0x4488cc,
            transparent: true,
            opacity: 0.7,
            roughness: 0.1,
            metalness: 0.3
        });

        this.water = new THREE.Mesh(waterGeometry, waterMaterial);
        this.water.rotation.x = -Math.PI / 2;
        this.water.position.set(-4.5, 0.8, 0);
        this.scene.add(this.water);

        const waterGeometry2 = new THREE.PlaneGeometry(3, 2);
        const water2 = new THREE.Mesh(waterGeometry2, waterMaterial.clone());
        water2.rotation.x = -Math.PI / 2;
        water2.position.set(0, 0.8, 0);
        water2.material.opacity = 0.5;
        this.scene.add(water2);
    }

    setSpeed(rpm) {
        this.wheelSpeedRPM = rpm;
    }

    setPestleMass(mass) {
        this.pestleMass = mass;
        const scale = 0.8 + (mass / 50) * 0.6;
        if (this.pestleHead) {
            this.pestleHead.scale.set(scale, scale * 0.8, scale);
        }
    }

    togglePlay() {
        this.isPlaying = !this.isPlaying;
        return this.isPlaying;
    }

    toggleParticles() {
        this.showParticles = !this.showParticles;
        if (this.particleSystem) {
            this.particleSystem.setActive(this.showParticles);
        }
        return this.showParticles;
    }

    resetView() {
        this.camera.position.set(5, 4, 6);
        this.camera.lookAt(0, 1, 0);
        if (this.controls && this.controls.reset) {
            this.controls.reset();
        }
    }

    reset() {
        this.time = 0;
        this.camAngle = 0;
        this.pestlePosition = 0;
        this.pestleVelocity = 0;
        this.impactCount = 0;
        if (this.particleSystem) {
            this.particleSystem.reset();
        }
    }

    update(deltaTime) {
        if (!this.isPlaying) return;

        this.time += deltaTime;

        const angularVelocity = (this.wheelSpeedRPM * 2 * Math.PI) / 60;
        this.camAngle += angularVelocity * deltaTime;
        this.camAngle = this.camAngle % (2 * Math.PI);

        if (this.wheelGroup) {
            this.wheelGroup.rotation.z = -this.camAngle;
        }

        if (this.camGroup) {
            this.camGroup.rotation.y = this.camAngle;
        }

        this.updatePestle(deltaTime, angularVelocity);

        if (this.particleSystem) {
            this.particleSystem.update(deltaTime);
        }
        if (this.shockwave) {
            this.shockwave.update(deltaTime);
        }
    }

    updatePestle(deltaTime, angularVelocity) {
        const baseHeight = 1.0;
        const maxLift = this.camEccentricity * 4;
        const gravity = 9.81;
        const mass = this.pestleMass;

        const bufferSpringStiffness = 8000.0;
        const bufferSpringPreload = 0.02;
        const bufferSpringMaxCompression = 0.05;
        const damping = 0.98;

        const camDisplacement = this.calculateCamDisplacement(this.camAngle);
        const springEngageThreshold = baseHeight + maxLift - bufferSpringPreload;

        let springForce = 0.0;
        if (this.pestlePosition > springEngageThreshold) {
            let compression = this.pestlePosition - springEngageThreshold;
            compression = Math.min(compression, bufferSpringMaxCompression);
            springForce = -bufferSpringStiffness * compression * (1.0 + compression * 10.0) / mass;
        }

        const targetHeight = baseHeight + camDisplacement * 2;

        const acceleration = (targetHeight - this.pestlePosition - this.pestleVelocity * 0.1) * 50;
        const gravityEffect = -gravity * 0.1;

        this.pestleVelocity += (acceleration + gravityEffect + springForce) * deltaTime;
        this.pestleVelocity *= damping;

        const oldPosition = this.pestlePosition;
        this.pestlePosition += this.pestleVelocity * deltaTime;

        const minPosition = baseHeight - 0.05;
        const maxPosition = baseHeight + maxLift + bufferSpringMaxCompression;

        let wasPounding = false;

        if (this.pestlePosition <= minPosition) {
            if (this.pestleVelocity < 0) {
                this.pestlePosition = minPosition;
                this.pestleVelocity = -this.pestleVelocity * 0.3;
                wasPounding = true;
                this.impactCount++;

                if (this.onPounding) {
                    const impactEnergy = 0.5 * mass * this.pestleVelocity * this.pestleVelocity;
                    const force = mass * Math.abs(this.pestleVelocity) / 0.01;
                    this.onPounding(impactEnergy, force);
                }

                if (this.shockwave) {
                    this.shockwave.trigger();
                }
            }
        }

        if (this.pestlePosition >= maxPosition && this.pestleVelocity > 0) {
            this.pestlePosition = maxPosition;
            this.pestleVelocity = -this.pestleVelocity * 0.3;
        }

        if (this.pestleGroup) {
            this.pestleGroup.position.y = this.pestlePosition;
        }

        if (this.onUpdate) {
            this.onUpdate({
                time: this.time,
                camAngle: this.camAngle,
                pestlePosition: this.pestlePosition - baseHeight + 0.05,
                pestleVelocity: this.pestleVelocity,
                isPounding: wasPounding,
                wheelSpeed: this.wheelSpeedRPM
            });
        }
    }

    calculateCamDisplacement(angle) {
        const r = this.camRadius * 2;
        const e = this.camEccentricity * 2;
        const baseHeight = r;

        const displacement = r - e * Math.cos(angle) + Math.sqrt(r * r - e * e * Math.sin(angle) * Math.sin(angle));
        return Math.max(0, displacement - baseHeight);
    }

    animate() {
        requestAnimationFrame(() => this.animate());

        const deltaTime = 1 / 60;
        this.update(deltaTime);

        if (this.controls && this.controls.update) {
            this.controls.update();
        }
        this.renderer.render(this.scene, this.camera);
    }

    onResize() {
        const rect = this.container.getBoundingClientRect();
        const width = rect.width;
        const height = rect.height;

        this.camera.aspect = width / height;
        this.camera.updateProjectionMatrix();

        this.renderer.setSize(width, height);
    }

    getState() {
        return {
            time: this.time,
            camAngle: this.camAngle,
            pestlePosition: this.pestlePosition,
            pestleVelocity: this.pestleVelocity,
            isPounding: this.isPounding,
            wheelSpeed: this.wheelSpeedRPM,
            impactCount: this.impactCount
        };
    }

    getParticleSystem() {
        return this.particleSystem;
    }

    triggerPoundingEffects(impactEnergy, force) {
        if (this.particleSystem) {
            this.particleSystem.triggerPounding(impactEnergy, force);
        }
    }
}
