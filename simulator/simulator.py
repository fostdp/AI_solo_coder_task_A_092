import time
import json
import random
import math
import requests
import argparse
import os
from datetime import datetime, timezone
from dataclasses import dataclass, asdict
from typing import List, Optional, Dict

API_BASE_URL = os.environ.get("API_BASE_URL", "http://localhost:8080/api")

GRAIN_TYPES: Dict[str, Dict] = {
    "rice": {
        "name": "水稻",
        "initial_size": 5.0,
        "hardness": 0.75,
        "optimal_moisture": 0.12,
        "min_moisture": 0.08,
        "max_moisture": 0.18,
        "density": 850.0,
        "color": "#F5DEB3",
        "breakage_factor": 1.0,
    },
    "wheat": {
        "name": "小麦",
        "initial_size": 6.0,
        "hardness": 0.85,
        "optimal_moisture": 0.14,
        "min_moisture": 0.10,
        "max_moisture": 0.20,
        "density": 780.0,
        "color": "#F5DEB3",
        "breakage_factor": 0.9,
    },
    "corn": {
        "name": "玉米",
        "initial_size": 8.0,
        "hardness": 0.65,
        "optimal_moisture": 0.15,
        "min_moisture": 0.10,
        "max_moisture": 0.22,
        "density": 720.0,
        "color": "#FFD700",
        "breakage_factor": 1.2,
    },
    "millet": {
        "name": "小米",
        "initial_size": 3.0,
        "hardness": 0.90,
        "optimal_moisture": 0.11,
        "min_moisture": 0.07,
        "max_moisture": 0.16,
        "density": 900.0,
        "color": "#DEB887",
        "breakage_factor": 0.8,
    },
    "sorghum": {
        "name": "高粱",
        "initial_size": 4.5,
        "hardness": 0.80,
        "optimal_moisture": 0.13,
        "min_moisture": 0.09,
        "max_moisture": 0.18,
        "density": 820.0,
        "color": "#8B4513",
        "breakage_factor": 1.1,
    },
    "barley": {
        "name": "大麦",
        "initial_size": 5.5,
        "hardness": 0.70,
        "optimal_moisture": 0.13,
        "min_moisture": 0.09,
        "max_moisture": 0.19,
        "density": 750.0,
        "color": "#D2B48C",
        "breakage_factor": 0.95,
    },
}


@dataclass
class SensorReading:
    timestamp: str
    device_id: str
    water_wheel_speed: float
    pestle_displacement: float
    pounding_force: float
    grain_particle_size: float
    temperature: float
    vibration: float
    moisture_content: float


class WatermillSensorSimulator:
    def __init__(
        self,
        device_id: str,
        base_speed: float = 25.0,
        pestle_mass: float = 25.0,
        cam_radius: float = 0.3,
        cam_eccentricity: float = 0.15,
        grain_type: str = "rice",
        moisture_content: Optional[float] = None,
    ):
        self.device_id = device_id
        self.base_speed = base_speed
        self.pestle_mass = pestle_mass
        self.cam_radius = cam_radius
        self.cam_eccentricity = cam_eccentricity

        if grain_type not in GRAIN_TYPES:
            raise ValueError(f"Unknown grain type: {grain_type}. Available: {list(GRAIN_TYPES.keys())}")

        self.grain_type = grain_type
        self.grain_config = GRAIN_TYPES[grain_type]
        self.initial_particle_size = self.grain_config["initial_size"]
        self.grain_hardness = self.grain_config["hardness"]
        self.breakage_factor = self.grain_config["breakage_factor"]

        if moisture_content is None:
            moisture_content = self.grain_config["optimal_moisture"]

        min_moisture = self.grain_config["min_moisture"]
        max_moisture = self.grain_config["max_moisture"]
        self.moisture_content = max(min_moisture, min(max_moisture, moisture_content))

        self.time = 0.0
        self.cam_angle = 0.0
        self.pestle_position = 0.0
        self.pestle_velocity = 0.0
        self.current_particle_size = self.initial_particle_size
        self.cumulative_impacts = 0
        self.temperature = 25.0
        self.vibration = 0.5

        self.gravity = 9.81
        self.restitution = 0.3
        self.damping = 0.98

        self.buffer_spring_stiffness = 8000.0
        self.buffer_spring_preload = 0.02
        self.buffer_spring_max_compression = 0.05

        self.speed_variation = 0.0
        self.jammed = False
        self.jam_timer = 0.0

        self._moisture_correction = self._calculate_moisture_correction()

    def step(self, dt: float) -> SensorReading:
        self.time += dt

        if self.jammed:
            self.jam_timer -= dt
            if self.jam_timer <= 0:
                self.jammed = False
                print(f"[{self.device_id}] Jam resolved")
            return self._generate_reading()

        self._update_speed_variation(dt)

        current_speed = self.base_speed + self.speed_variation
        angular_velocity = current_speed * 2 * math.pi / 60
        self.cam_angle += angular_velocity * dt
        self.cam_angle = self.cam_angle % (2 * math.pi)

        self._update_pestle_dynamics(dt, angular_velocity)

        self._update_temperature(dt)
        self._update_vibration(dt)

        if self._detect_jam():
            self.jammed = True
            self.jam_timer = random.uniform(3, 8)
            print(f"[{self.device_id}] Jam detected! Duration: ~{self.jam_timer:.1f}s")

        return self._generate_reading()

    def _update_speed_variation(self, dt: float):
        target_variation = random.uniform(-3, 3)
        self.speed_variation += (target_variation - self.speed_variation) * dt * 0.5

    def _calculate_cam_displacement(self, angle: float) -> float:
        r = self.cam_radius
        e = self.cam_eccentricity
        base_height = r

        displacement = (
            r - e * math.cos(angle)
            + math.sqrt(r * r - e * e * math.sin(angle) * math.sin(angle))
        )
        return max(0.0, displacement - base_height)

    def _update_pestle_dynamics(self, dt: float, angular_velocity: float):
        cam_displacement = self._calculate_cam_displacement(self.cam_angle)

        max_lift = max(self.cam_eccentricity * 2.0, cam_displacement)
        spring_engage_threshold = max_lift - self.buffer_spring_preload

        spring_force = 0.0
        if self.pestle_position > spring_engage_threshold:
            compression = self.pestle_position - spring_engage_threshold
            compression = min(compression, self.buffer_spring_max_compression)
            spring_force = -self.buffer_spring_stiffness * compression * (1.0 + compression * 10.0)

        damping_force = -self.damping * self.pestle_velocity
        gravity_force = -self.pestle_mass * self.gravity

        cam_force = cam_displacement * 5000.0 if cam_displacement > 0 else 0.0

        net_force = gravity_force + damping_force + spring_force + cam_force
        acceleration = net_force / self.pestle_mass

        new_velocity = self.pestle_velocity + acceleration * dt
        new_position = (
            self.pestle_position
            + self.pestle_velocity * dt
            + 0.5 * acceleration * dt * dt
        )

        min_position = 0.0
        max_position = max_lift + self.buffer_spring_max_compression

        if new_position <= min_position and new_velocity < 0:
            new_position = min_position
            impact_velocity = abs(new_velocity)
            new_velocity = -new_velocity * self.restitution

            impact_energy = 0.5 * self.pestle_mass * impact_velocity * impact_velocity
            self._process_impact(impact_energy)

            self.cumulative_impacts += 1

        if new_position >= max_position and new_velocity > 0:
            new_position = max_position
            new_velocity = -new_velocity * 0.3

        self.pestle_position = new_position
        self.pestle_velocity = new_velocity

    def _process_impact(self, impact_energy: float):
        moisture_correction = self._calculate_moisture_correction()

        breakage_probability = min(
            1.0,
            (impact_energy / (self.pestle_mass * 100))
            * (1.0 - self.grain_hardness * 0.5)
            * 0.3
            * moisture_correction,
        )

        if random.random() < breakage_probability:
            size_reduction = (
                self.current_particle_size
                * breakage_probability
                * (0.02 + random.random() * 0.03)
                * moisture_correction
            )
            self.current_particle_size = max(0.1, self.current_particle_size - size_reduction)

        self.temperature += impact_energy * 0.001
        self.vibration = min(5.0, self.vibration + impact_energy * 0.01)

    def _calculate_moisture_correction(self) -> float:
        mc = self.moisture_content
        optimal_mc = 0.12
        if mc <= optimal_mc:
            return 1.0
        else:
            excess_moisture = mc - optimal_mc
            correction_factor = math.exp(-excess_moisture * 8.0)
            plasticizing_effect = 1.0 - excess_moisture * 2.5
            return max(0.1, correction_factor * plasticizing_effect)

    def _update_temperature(self, dt: float):
        ambient_temp = 25.0
        cooling_rate = 0.02
        self.temperature += (ambient_temp - self.temperature) * cooling_rate * dt

    def _update_vibration(self, dt: float):
        decay_rate = 2.0
        base_vibration = 0.3 + abs(self.speed_variation) * 0.1
        self.vibration += (base_vibration - self.vibration) * decay_rate * dt

    def _detect_jam(self) -> bool:
        if self.base_speed < 5:
            return False
        jam_probability = 0.0001 * (self.base_speed / 30)
        return random.random() < jam_probability

    def _generate_reading(self) -> SensorReading:
        current_speed = self.base_speed + self.speed_variation
        pounding_force = self._calculate_pounding_force()

        noise_force = random.gauss(0, pounding_force * 0.05)
        noise_size = random.gauss(0, self.current_particle_size * 0.02)

        return SensorReading(
            timestamp=datetime.now(timezone.utc).isoformat(),
            device_id=self.device_id,
            water_wheel_speed=round(current_speed + random.gauss(0, 0.2), 2),
            pestle_displacement=round(self.pestle_position, 4),
            pounding_force=round(max(0, pounding_force + noise_force), 1),
            grain_particle_size=round(max(0.1, self.current_particle_size + noise_size), 3),
            temperature=round(self.temperature + random.gauss(0, 0.2), 1),
            vibration=round(max(0, self.vibration + random.gauss(0, 0.1)), 3),
            moisture_content=round(self.moisture_content, 3),
        )

    def _calculate_pounding_force(self) -> float:
        if self.jammed:
            return self.pestle_mass * self.gravity * 0.1

        static_force = self.pestle_mass * self.gravity
        impact_velocity = abs(self.pestle_velocity)

        if impact_velocity > 0.1 and self.pestle_position < 0.01:
            impact_duration = 0.005
            impact_force = self.pestle_mass * impact_velocity * (1 + self.restitution) / impact_duration
            return static_force + impact_force

        return static_force

    def set_speed(self, speed: float):
        self.base_speed = speed

    def set_pestle_mass(self, mass: float):
        self.pestle_mass = mass

    def set_moisture_content(self, moisture: float):
        self.moisture_content = max(0.05, min(0.4, moisture))

    def set_jammed(self, jammed: bool, duration: float = 5.0):
        self.jammed = jammed
        self.jam_timer = duration if jammed else 0.0

    def reset(self):
        self.time = 0.0
        self.cam_angle = 0.0
        self.pestle_position = 0.0
        self.pestle_velocity = 0.0
        self.current_particle_size = self.initial_particle_size
        self.cumulative_impacts = 0
        self.temperature = 25.0
        self.vibration = 0.5
        self.moisture_content = 0.12
        self.jammed = False
        self.jam_timer = 0.0
        print(f"[{self.device_id}] Simulator reset")


def send_reading(reading: SensorReading, batch: bool = False) -> bool:
    try:
        if batch:
            return True

        response = requests.post(
            f"{API_BASE_URL}/sensor/ingest",
            json=asdict(reading),
            timeout=5,
        )
        return response.status_code == 200
    except requests.exceptions.RequestException as e:
        print(f"Failed to send reading: {e}")
        return False


def send_batch_readings(readings: List[SensorReading]) -> bool:
    try:
        response = requests.post(
            f"{API_BASE_URL}/sensor/batch",
            json=[asdict(r) for r in readings],
            timeout=10,
        )
        return response.status_code == 200
    except requests.exceptions.RequestException as e:
        print(f"Failed to send batch: {e}")
        return False


def run_single_device(
    device_id: str,
    speed: float = 25.0,
    interval: float = 60.0,
    duration: Optional[float] = None,
    batch_mode: bool = False,
    batch_size: int = 10,
    grain_type: str = "rice",
    moisture_content: Optional[float] = None,
):
    grain_config = GRAIN_TYPES.get(grain_type, GRAIN_TYPES["rice"])
    print(f"Starting simulator for device: {device_id}")
    print(f"  Base speed: {speed} RPM")
    print(f"  Grain type: {grain_type} ({grain_config['name']})")
    print(f"  Moisture: {moisture_content if moisture_content else grain_config['optimal_moisture']:.2%}")
    print(f"  Interval: {interval}s")
    print(f"  Batch mode: {batch_mode}")
    print(f"  API URL: {API_BASE_URL}")
    print("-" * 50)

    simulator = WatermillSensorSimulator(
        device_id=device_id,
        base_speed=speed,
        grain_type=grain_type,
        moisture_content=moisture_content,
    )

    batch_buffer: List[SensorReading] = []
    count = 0
    start_time = time.time()

    try:
        while True:
            if duration and (time.time() - start_time) > duration:
                print(f"\nDuration reached ({duration}s). Stopping.")
                break

            reading = simulator.step(interval)
            count += 1

            if batch_mode:
                batch_buffer.append(reading)
                if len(batch_buffer) >= batch_size:
                    success = send_batch_readings(batch_buffer)
                    status = "✓" if success else "✗"
                    print(f"[{reading.timestamp}] {status} Sent batch of {len(batch_buffer)} readings")
                    batch_buffer.clear()
            else:
                success = send_reading(reading)
                status = "✓" if success else "✗"

                if count % 10 == 0:
                    print(
                        f"[{reading.timestamp}] {status} #{count} "
                        f"speed={reading.water_wheel_speed:.1f}RPM "
                        f"force={reading.pounding_force:.0f}N "
                        f"size={reading.grain_particle_size:.3f}mm "
                        f"impacts={simulator.cumulative_impacts}"
                    )

            time.sleep(interval)

    except KeyboardInterrupt:
        print("\nStopped by user")

    finally:
        if batch_buffer and batch_mode:
            send_batch_readings(batch_buffer)
            print(f"Sent remaining {len(batch_buffer)} readings")

        print(f"\nTotal readings sent: {count}")
        print(f"Total impacts: {simulator.cumulative_impacts}")
        print(f"Final particle size: {simulator.current_particle_size:.3f}mm")


def run_multiple_devices(
    device_ids: List[str],
    speed_range: tuple = (15, 35),
    interval: float = 60.0,
    duration: Optional[float] = None,
    grain_type: str = "rice",
):
    grain_config = GRAIN_TYPES.get(grain_type, GRAIN_TYPES["rice"])
    print(f"Starting simulators for {len(device_ids)} devices: {', '.join(device_ids)}")
    print(f"  Speed range: {speed_range[0]}-{speed_range[1]} RPM")
    print(f"  Grain type: {grain_type} ({grain_config['name']})")
    print(f"  Interval: {interval}s")
    print("-" * 50)

    simulators = []
    for device_id in device_ids:
        speed = random.uniform(*speed_range)
        sim = WatermillSensorSimulator(
            device_id=device_id,
            base_speed=speed,
            grain_type=grain_type,
        )
        simulators.append(sim)
        print(f"  {device_id}: {speed:.1f} RPM")

    count = 0
    start_time = time.time()

    try:
        while True:
            if duration and (time.time() - start_time) > duration:
                break

            readings = []
            for sim in simulators:
                reading = sim.step(interval)
                readings.append(reading)

            success = send_batch_readings(readings)
            count += 1

            if count % 5 == 0:
                status = "✓" if success else "✗"
                print(
                    f"[{datetime.now().strftime('%H:%M:%S')}] {status} "
                    f"Batch #{count} ({len(readings)} devices)"
                )

            time.sleep(interval)

    except KeyboardInterrupt:
        print("\nStopped by user")

    print(f"\nTotal batches: {count}")


def generate_historical_data(
    device_id: str,
    hours: int = 24,
    speed: float = 25.0,
    interval: float = 60.0,
    grain_type: str = "rice",
    moisture_content: Optional[float] = None,
):
    grain_config = GRAIN_TYPES.get(grain_type, GRAIN_TYPES["rice"])
    print(f"Generating {hours}h of historical data for {device_id}...")
    print(f"  Grain type: {grain_type} ({grain_config['name']})")
    print(f"  Base speed: {speed} RPM")
    print(f"  Interval: {interval}s")

    simulator = WatermillSensorSimulator(
        device_id=device_id,
        base_speed=speed,
        grain_type=grain_type,
        moisture_content=moisture_content,
    )

    total_readings = int(hours * 3600 / interval)
    readings: List[SensorReading] = []
    batch_size = 100

    for i in range(total_readings):
        reading = simulator.step(interval)
        readings.append(reading)

        if len(readings) >= batch_size:
            send_batch_readings(readings)
            readings.clear()
            progress = (i + 1) / total_readings * 100
            print(f"\rProgress: {progress:.1f}%", end="", flush=True)

    if readings:
        send_batch_readings(readings)

    print(f"\nGenerated {total_readings} readings")


def main():
    global API_BASE_URL
    parser = argparse.ArgumentParser(description="水碓传感器模拟器")
    parser.add_argument(
        "--device",
        type=str,
        default=os.environ.get("DEVICE_ID", "mill-001"),
        help="设备ID (默认: mill-001)",
    )
    parser.add_argument(
        "--speed",
        type=float,
        default=float(os.environ.get("WHEEL_SPEED_RPM", "25.0")),
        help="基础转速 RPM (默认: 25)",
    )
    parser.add_argument(
        "--grain",
        type=str,
        default=os.environ.get("GRAIN_TYPE", "rice"),
        choices=list(GRAIN_TYPES.keys()),
        help=f"谷物种类 (默认: rice). 可选: {', '.join(GRAIN_TYPES.keys())}",
    )
    parser.add_argument(
        "--moisture",
        type=float,
        default=None,
        help="含水率 (默认: 谷物最优含水率)",
    )
    parser.add_argument(
        "--interval",
        type=float,
        default=float(os.environ.get("SEND_INTERVAL_MS", "1000")) / 1000.0,
        help="采样间隔秒 (默认: 1.0)",
    )
    parser.add_argument(
        "--duration",
        type=float,
        default=None,
        help="运行时长秒 (默认: 无限)",
    )
    parser.add_argument(
        "--multi",
        action="store_true",
        help="多设备模式",
    )
    parser.add_argument(
        "--devices",
        type=str,
        nargs="+",
        default=["mill-001", "mill-002"],
        help="多设备ID列表",
    )
    parser.add_argument(
        "--batch",
        action="store_true",
        help="批量发送模式",
    )
    parser.add_argument(
        "--batch-size",
        type=int,
        default=10,
        help="批量大小 (默认: 10)",
    )
    parser.add_argument(
        "--historical",
        type=int,
        default=None,
        help="生成N小时历史数据",
    )
    parser.add_argument(
        "--api-url",
        type=str,
        default=os.environ.get("API_BASE_URL", API_BASE_URL),
        help="API基础URL",
    )
    parser.add_argument(
        "--list-grains",
        action="store_true",
        help="列出所有支持的谷物种类并退出",
    )

    args = parser.parse_args()
    API_BASE_URL = args.api_url

    if args.list_grains:
        print("支持的谷物种类:")
        for key, config in GRAIN_TYPES.items():
            print(f"  {key:10s} - {config['name']:8s} 初始粒度: {config['initial_size']:.1f}mm, 硬度: {config['hardness']:.2f}, 最优含水率: {config['optimal_moisture']*100:.0f}%")
        return

    if args.historical:
        generate_historical_data(
            device_id=args.device,
            hours=args.historical,
            speed=args.speed,
            interval=args.interval,
            grain_type=args.grain,
            moisture_content=args.moisture,
        )
    elif args.multi:
        run_multiple_devices(
            device_ids=args.devices,
            speed_range=(args.speed * 0.6, args.speed * 1.4),
            interval=args.interval,
            duration=args.duration,
            grain_type=args.grain,
        )
    else:
        run_single_device(
            device_id=args.device,
            speed=args.speed,
            interval=args.interval,
            duration=args.duration,
            batch_mode=args.batch,
            batch_size=args.batch_size,
            grain_type=args.grain,
            moisture_content=args.moisture,
        )


if __name__ == "__main__":
    main()
