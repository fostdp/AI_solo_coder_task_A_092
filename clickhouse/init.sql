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
    vibration Float64 DEFAULT 0,
    moisture_content Float64 DEFAULT 0.12
) ENGINE = MergeTree()
ORDER BY (device_id, timestamp)
TTL timestamp + INTERVAL 7 DAY
    TO VOLUME 'hot'
    , timestamp + INTERVAL 30 DAY
    TO VOLUME 'warm'
    , timestamp + INTERVAL 90 DAY
    DELETE
SETTINGS index_granularity = 8192;

CREATE TABLE IF NOT EXISTS efficiency_metrics (
    timestamp DateTime64(3) DEFAULT now64(),
    device_id String,
    theoretical_energy Float64,
    actual_energy Float64,
    efficiency Float64,
    reduction_ratio Float64,
    average_particle_size Float64,
    throughput Float64,
    specific_energy Float64,
    cumulative_impact_energy Float64,
    total_impacts UInt64
) ENGINE = MergeTree()
ORDER BY (device_id, timestamp)
TTL timestamp + INTERVAL 30 DAY
    , timestamp + INTERVAL 180 DAY
    DELETE
SETTINGS index_granularity = 8192;

CREATE TABLE IF NOT EXISTS alerts (
    timestamp DateTime64(3) DEFAULT now64(),
    device_id String,
    alert_type String,
    severity String,
    message String,
    resolved UInt8 DEFAULT 0
) ENGINE = MergeTree()
ORDER BY (device_id, timestamp, severity)
TTL timestamp + INTERVAL 365 DAY;

CREATE TABLE IF NOT EXISTS simulation_params (
    device_id String,
    cam_radius Float64,
    cam_eccentricity Float64,
    pestle_mass Float64,
    pestle_length Float64,
    grain_initial_size Float64,
    grain_hardness Float64,
    moisture_content Float64 DEFAULT 0.12,
    buffer_spring_stiffness Float64 DEFAULT 8000.0,
    buffer_spring_preload Float64 DEFAULT 0.02,
    buffer_spring_max_compression Float64 DEFAULT 0.05,
    updated_at DateTime64(3) DEFAULT now64()
) ENGINE = ReplacingMergeTree(updated_at)
ORDER BY device_id;

CREATE TABLE IF NOT EXISTS sensor_data_5m (
    timestamp DateTime64(3),
    device_id String,
    avg_wheel_speed Float64,
    max_wheel_speed Float64,
    min_wheel_speed Float64,
    avg_pounding_force Float64,
    max_pounding_force Float64,
    min_pounding_force Float64,
    avg_particle_size Float64,
    avg_temperature Float64,
    avg_vibration Float64,
    avg_moisture_content Float64,
    sample_count UInt64
) ENGINE = SummingMergeTree()
ORDER BY (device_id, timestamp)
TTL timestamp + INTERVAL 365 DAY;

CREATE MATERIALIZED VIEW IF NOT EXISTS sensor_data_5m_mv
TO sensor_data_5m
AS SELECT
    toStartOfFiveMinutes(timestamp) AS timestamp,
    device_id,
    avg(water_wheel_speed) AS avg_wheel_speed,
    max(water_wheel_speed) AS max_wheel_speed,
    min(water_wheel_speed) AS min_wheel_speed,
    avg(pounding_force) AS avg_pounding_force,
    max(pounding_force) AS max_pounding_force,
    min(pounding_force) AS min_pounding_force,
    avg(grain_particle_size) AS avg_particle_size,
    avg(temperature) AS avg_temperature,
    avg(vibration) AS avg_vibration,
    avg(moisture_content) AS avg_moisture_content,
    count() AS sample_count
FROM sensor_data
GROUP BY device_id, timestamp;

CREATE TABLE IF NOT EXISTS sensor_data_15m (
    timestamp DateTime64(3),
    device_id String,
    avg_wheel_speed Float64,
    max_wheel_speed Float64,
    min_wheel_speed Float64,
    avg_pounding_force Float64,
    max_pounding_force Float64,
    min_pounding_force Float64,
    avg_particle_size Float64,
    avg_temperature Float64,
    avg_vibration Float64,
    avg_moisture_content Float64,
    sample_count UInt64
) ENGINE = SummingMergeTree()
ORDER BY (device_id, timestamp)
TTL timestamp + INTERVAL 365 DAY;

CREATE MATERIALIZED VIEW IF NOT EXISTS sensor_data_15m_mv
TO sensor_data_15m
AS SELECT
    toStartOfFifteenMinutes(timestamp) AS timestamp,
    device_id,
    avg(water_wheel_speed) AS avg_wheel_speed,
    max(water_wheel_speed) AS max_wheel_speed,
    min(water_wheel_speed) AS min_wheel_speed,
    avg(pounding_force) AS avg_pounding_force,
    max(pounding_force) AS max_pounding_force,
    min(pounding_force) AS min_pounding_force,
    avg(grain_particle_size) AS avg_particle_size,
    avg(temperature) AS avg_temperature,
    avg(vibration) AS avg_vibration,
    avg(moisture_content) AS avg_moisture_content,
    count() AS sample_count
FROM sensor_data
GROUP BY device_id, timestamp;

CREATE TABLE IF NOT EXISTS sensor_data_1h (
    timestamp DateTime64(3),
    device_id String,
    avg_wheel_speed Float64,
    max_wheel_speed Float64,
    min_wheel_speed Float64,
    avg_pounding_force Float64,
    max_pounding_force Float64,
    min_pounding_force Float64,
    avg_particle_size Float64,
    avg_temperature Float64,
    avg_vibration Float64,
    avg_moisture_content Float64,
    p95_wheel_speed Float64,
    p95_pounding_force Float64,
    sample_count UInt64
) ENGINE = SummingMergeTree()
ORDER BY (device_id, timestamp)
TTL timestamp + INTERVAL 365 DAY;

CREATE MATERIALIZED VIEW IF NOT EXISTS sensor_data_1h_mv
TO sensor_data_1h
AS SELECT
    toStartOfHour(timestamp) AS timestamp,
    device_id,
    avg(water_wheel_speed) AS avg_wheel_speed,
    max(water_wheel_speed) AS max_wheel_speed,
    min(water_wheel_speed) AS min_wheel_speed,
    avg(pounding_force) AS avg_pounding_force,
    max(pounding_force) AS max_pounding_force,
    min(pounding_force) AS min_pounding_force,
    avg(grain_particle_size) AS avg_particle_size,
    avg(temperature) AS avg_temperature,
    avg(vibration) AS avg_vibration,
    avg(moisture_content) AS avg_moisture_content,
    quantile(0.95)(water_wheel_speed) AS p95_wheel_speed,
    quantile(0.95)(pounding_force) AS p95_pounding_force,
    count() AS sample_count
FROM sensor_data
GROUP BY device_id, timestamp;

CREATE TABLE IF NOT EXISTS sensor_data_1d (
    timestamp DateTime64(3),
    device_id String,
    avg_wheel_speed Float64,
    max_wheel_speed Float64,
    min_wheel_speed Float64,
    avg_pounding_force Float64,
    max_pounding_force Float64,
    min_pounding_force Float64,
    avg_particle_size Float64,
    avg_efficiency Float64,
    avg_moisture_content Float64,
    total_impacts UInt64,
    total_energy Float64,
    alert_count UInt64,
    sample_count UInt64
) ENGINE = SummingMergeTree()
ORDER BY (device_id, timestamp)
TTL timestamp + INTERVAL 365 DAY;

CREATE TABLE IF NOT EXISTS efficiency_daily (
    timestamp DateTime64(3),
    device_id String,
    avg_efficiency Float64,
    max_efficiency Float64,
    min_efficiency Float64,
    avg_reduction_ratio Float64,
    avg_throughput Float64,
    avg_specific_energy Float64,
    total_impacts UInt64,
    total_theoretical_energy Float64,
    total_actual_energy Float64
) ENGINE = SummingMergeTree()
ORDER BY (device_id, timestamp)
TTL timestamp + INTERVAL 365 DAY;

CREATE MATERIALIZED VIEW IF NOT EXISTS efficiency_daily_mv
TO efficiency_daily
AS SELECT
    toStartOfDay(timestamp) AS timestamp,
    device_id,
    avg(efficiency) AS avg_efficiency,
    max(efficiency) AS max_efficiency,
    min(efficiency) AS min_efficiency,
    avg(reduction_ratio) AS avg_reduction_ratio,
    avg(throughput) AS avg_throughput,
    avg(specific_energy) AS avg_specific_energy,
    sum(total_impacts) AS total_impacts,
    sum(theoretical_energy) AS total_theoretical_energy,
    sum(actual_energy) AS total_actual_energy
FROM efficiency_metrics
GROUP BY device_id, timestamp;

CREATE TABLE IF NOT EXISTS alerts_daily (
    timestamp DateTime64(3),
    device_id String,
    alert_type String,
    severity String,
    count UInt64
) ENGINE = SummingMergeTree()
ORDER BY (device_id, timestamp, alert_type, severity)
TTL timestamp + INTERVAL 365 DAY;

CREATE MATERIALIZED VIEW IF NOT EXISTS alerts_daily_mv
TO alerts_daily
AS SELECT
    toStartOfDay(timestamp) AS timestamp,
    device_id,
    alert_type,
    severity,
    count() AS count
FROM alerts
GROUP BY device_id, timestamp, alert_type, severity;

INSERT INTO simulation_params (
    device_id, cam_radius, cam_eccentricity, pestle_mass,
    pestle_length, grain_initial_size, grain_hardness,
    moisture_content, buffer_spring_stiffness, buffer_spring_preload, buffer_spring_max_compression
) VALUES
('mill-001', 0.3, 0.15, 25.0, 1.2, 5.0, 0.8, 0.12, 8000.0, 0.02, 0.05),
('mill-002', 0.35, 0.18, 30.0, 1.3, 5.0, 0.75, 0.12, 8000.0, 0.02, 0.05);
