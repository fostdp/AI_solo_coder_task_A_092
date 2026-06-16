CREATE DATABASE IF NOT EXISTS watermill_db;

USE watermill_db;

CREATE TABLE IF NOT EXISTS sensor_data (
    timestamp DateTime64(3) DEFAULT now64(),
    device_id String,
    water_wheel_speed Float64,
    pestle_displacement Float64,
    pounding_force Float64,
    grain_particle_size Float64,
    temperature Float64 DEFAULT 0,
    vibration Float64 DEFAULT 0
) ENGINE = MergeTree()
ORDER BY (device_id, timestamp)
TTL timestamp + INTERVAL 30 DAY;

CREATE TABLE IF NOT EXISTS efficiency_metrics (
    timestamp DateTime64(3) DEFAULT now64(),
    device_id String,
    crushing_efficiency Float64,
    energy_consumption Float64,
    throughput Float64,
    particle_size_reduction_ratio Float64,
    cumulative_impacts UInt32
) ENGINE = MergeTree()
ORDER BY (device_id, timestamp)
TTL timestamp + INTERVAL 90 DAY;

CREATE TABLE IF NOT EXISTS alerts (
    timestamp DateTime64(3) DEFAULT now64(),
    device_id String,
    alert_type String,
    severity String,
    message String,
    resolved UInt8 DEFAULT 0
) ENGINE = MergeTree()
ORDER BY (device_id, timestamp, severity)
TTL timestamp + INTERVAL 90 DAY;

CREATE TABLE IF NOT EXISTS simulation_params (
    device_id String,
    cam_radius Float64,
    cam_eccentricity Float64,
    pestle_mass Float64,
    pestle_length Float64,
    grain_initial_size Float64,
    grain_hardness Float64,
    updated_at DateTime64(3) DEFAULT now64()
) ENGINE = ReplacingMergeTree(updated_at)
ORDER BY device_id;

CREATE MATERIALIZED VIEW IF NOT EXISTS sensor_data_1h_mv
ENGINE = SummingMergeTree()
ORDER BY (device_id, time_bucket)
AS SELECT
    device_id,
    toStartOfHour(timestamp) AS time_bucket,
    avg(water_wheel_speed) AS avg_wheel_speed,
    max(water_wheel_speed) AS max_wheel_speed,
    avg(pounding_force) AS avg_pounding_force,
    max(pounding_force) AS max_pounding_force,
    avg(grain_particle_size) AS avg_particle_size,
    count() AS sample_count
FROM sensor_data
GROUP BY device_id, time_bucket;

INSERT INTO simulation_params (
    device_id, cam_radius, cam_eccentricity, pestle_mass,
    pestle_length, grain_initial_size, grain_hardness
) VALUES
('mill-001', 0.3, 0.15, 25.0, 1.2, 5.0, 0.8),
('mill-002', 0.35, 0.18, 30.0, 1.3, 5.0, 0.75);
