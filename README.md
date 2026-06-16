# 水碓舂捣动力学仿真与粉碎效率分析系统

## 目录

- [系统架构](#系统架构)
- [技术栈](#技术栈)
- [快速开始](#快速开始)
- [部署步骤](#部署步骤)
- [模拟器使用指南](#模拟器使用指南)
- [监控与指标](#监控与指标)
- [ClickHouse配置说明](#clickhouse配置说明)
- [前端优化](#前端优化)
- [故障排查](#故障排查)

---

## 系统架构

```
                          ┌─────────────────────────────────────────────────────────────┐
                          │                        监控层 (Monitoring)                    │
                          │                                                              │
                          │  ┌──────────────┐      ┌──────────────┐      ┌─────────────┐ │
                          │  │  Prometheus  │◄─────┤  Grafana     │◄─────┤  AlertManager│ │
                          │  │  (:9090)     │      │  (:3000)     │      │             │ │
                          │  └───────┬──────┘      └──────────────┘      └─────────────┘ │
                          └──────────┼───────────────────────────────────────────────────┘
                                     │ Metrics (HTTP)
          ┌──────────────────────────┼───────────────────────────────────────────────────┐
          │                          │                         应用层                     │
          │                          │                                                     │
          │  ┌──────────────────┐    │    ┌──────────────────┐    ┌──────────────────┐   │
          │  │  Rust Backend    │────┘    │  ClickHouse      │    │  MQTT Broker     │   │
          │  │  (:8080/:9090)   │────────►│  (:8123/:9363)   │◄───┤  EMQX (:1883)    │   │
          │  │  5 Pipeline      │         │  MergeTree        │    │  Dashboard:18083│   │
          │  └────────┬─────────┘         └──────────────────┘    └──────────────────┘   │
          │           │                    ▲                                              │
          │           │ Sensor Data        │ MQTT Alarm Push                                │
          │           │                    │                                              │
          │  ┌────────▼─────────┐          │    ┌──────────────────┐                      │
          │  │  Sensor Simulator│──────────┘    │  Frontend (Nginx) │                      │
          │  │  (Python)        │               │  (:8081)          │                      │
          │  │  6 Grain Types   │               │  Gzip/Brotli      │                      │
          │  └──────────────────┘               └──────────────────┘                      │
          │                                                                               │
          └───────────────────────────────────────────────────────────────────────────────┘
```

### 核心管道架构 (Rust Backend)

```
┌─────────────────┐     ┌────────────────────┐     ┌────────────────────┐
│  DTU Receiver   │────►│ Dynamics Simulator │────►│ Crushing Analyzer  │
│  (数据采集校验) │     │ (凸轮碰撞运动计算) │     │ (颗粒破碎效率评估) │
└────────┬────────┘     └──────────┬─────────┘     └─────────┬──────────┘
         │                         │                       │
         ▼                         ▼                       ▼
    Alarm MQTT ◄───────────────────┴───────────────────────┘
    (告警评估推送)
         │
         ▼
  ┌──────────────┐
  │ Database     │
  │ Writer       │
  └──────┬───────┘
         │
         ▼
    ClickHouse
```

---

## 技术栈

### 后端
- **Rust 1.75+** - 高性能系统级编程语言
- **Tokio** - 异步运行时，多模块管道通信
- **Axum** - HTTP Web框架
- **Tracing** - 结构化日志
- **Metrics + Prometheus** - 指标采集
- **ClickHouse** - 列式时序数据库
- **rumqttc** - MQTT异步客户端

### 前端
- **Three.js** - 3D渲染引擎
- **ShaderMaterial** - GPU粒子系统
- **Nginx** - Web服务器 + 反向代理

### 运维
- **Docker** - 容器化
- **Docker Compose** - 服务编排
- **Prometheus** - 监控系统
- **Grafana** - 可视化仪表盘

---

## 快速开始

### 前置要求
- Docker >= 24.0
- Docker Compose >= 2.20
- 8GB+ 可用内存
- 20GB+ 可用磁盘空间

### 一键启动

```bash
# 1. 复制环境变量配置
cp .env.example .env

# 2. 启动核心服务（Rust + ClickHouse + MQTT + Frontend）
docker compose up -d

# 3. 启动传感器模拟器（可选）
docker compose --profile simulator up -d

# 4. 启动监控栈（可选）
docker compose --profile monitoring up -d

# 5. 查看服务状态
docker compose ps
```

### 访问地址

| 服务 | 地址 | 账号/密码 |
|------|------|-----------|
| 前端 | http://localhost:8081 | - |
| Rust API | http://localhost:8080 | - |
| Prometheus | http://localhost:9090 | - |
| Grafana | http://localhost:3000 | admin / admin |
| EMQX Dashboard | http://localhost:18083 | admin / public |
| ClickHouse | http://localhost:8123 | default / (空) |

---

## 部署步骤

### 1. 环境准备

```bash
# 克隆项目
git clone <repository-url>
cd watermill-system

# 复制并配置环境变量
cp .env.example .env

# 按需修改 .env 配置
# - SIMULATOR_SPEED: 模拟器转速
# - SIMULATOR_GRAIN: 谷物类型
# - GRAFANA_ADMIN_PASSWORD: Grafana管理员密码
```

### 2. 构建与启动

#### 核心服务启动

```bash
# 构建并启动所有核心服务
docker compose build
docker compose up -d

# 查看启动日志
docker compose logs -f rust-backend

# 等待健康检查通过
docker compose ps
```

#### 可选服务启动

```bash
# 启动传感器模拟器
docker compose --profile simulator up -d

# 启动监控栈（Prometheus + Grafana）
docker compose --profile monitoring up -d

# 启动全部服务（核心 + 模拟器 + 监控）
docker compose --profile simulator --profile monitoring up -d
```

### 3. 验证部署

```bash
# 1. 验证Rust后端健康检查
curl http://localhost:8080/health

# 2. 验证ClickHouse连接
curl http://localhost:8123/?query=SELECT+1

# 3. 验证MQTT Broker
docker exec -it watermill-mqtt-broker-1 emqx_ctl status

# 4. 验证Prometheus指标
curl http://localhost:9090/metrics | grep watermill

# 5. 验证前端页面
curl -I http://localhost:8081
```

### 4. 数据初始化（可选）

```bash
# 生成24小时历史数据
cd simulator
pip install -r requirements.txt
python simulator.py --historical 24 --grain rice --speed 25
```

### 5. 停止与清理

```bash
# 停止服务
docker compose down

# 停止并删除数据卷（谨慎操作）
docker compose down -v

# 停止包括profiles的所有服务
docker compose --profile simulator --profile monitoring down
```

---

## 模拟器使用指南

### 支持的谷物种类

| 类型 | 名称 | 初始粒度 | 硬度 | 最优含水率 | 破碎系数 |
|------|------|----------|------|------------|----------|
| rice | 水稻 | 5.0mm | 0.75 | 12% | 1.0 |
| wheat | 小麦 | 6.0mm | 0.85 | 14% | 0.9 |
| corn | 玉米 | 8.0mm | 0.65 | 15% | 1.2 |
| millet | 小米 | 3.0mm | 0.90 | 11% | 0.8 |
| sorghum | 高粱 | 4.5mm | 0.80 | 13% | 1.1 |
| barley | 大麦 | 5.5mm | 0.70 | 13% | 0.95 |

### 运行方式

#### 方式1: Docker Compose（推荐）

```bash
# 方式A: 使用环境变量（docker-compose.yml中定义）
vim .env
# 修改:
# SIMULATOR_SPEED=30
# SIMULATOR_GRAIN=corn

docker compose --profile simulator up -d sensor-simulator

# 方式B: 命令行覆盖
docker compose run --rm sensor-simulator \
    python simulator.py --grain corn --speed 30 --interval 1
```

#### 方式2: 本地Python运行

```bash
cd simulator
pip install -r requirements.txt

# 查看帮助
python simulator.py --help

# 列出支持的谷物
python simulator.py --list-grains

# 基本运行（水稻，25RPM）
python simulator.py

# 指定谷物和转速
python simulator.py --grain corn --speed 30

# 指定含水率
python simulator.py --grain wheat --moisture 0.18

# 批量发送模式
python simulator.py --batch --batch-size 50

# 多设备模式
python simulator.py --multi --devices mill-001 mill-002 mill-003

# 生成历史数据
python simulator.py --historical 48 --grain rice --speed 25
```

### 环境变量配置

```bash
# 设备ID
DEVICE_ID=mill-001

# 水轮转速 (RPM)
WHEEL_SPEED_RPM=25

# 谷物类型 (rice/wheat/corn/millet/sorghum/barley)
GRAIN_TYPE=rice

# 含水率 (0.0-1.0)
MOISTURE_CONTENT=0.12

# 发送间隔 (毫秒)
SEND_INTERVAL_MS=1000

# API地址
API_BASE_URL=http://localhost:8080/api
```

### 模拟器物理模型

1. **凸轮机构动力学**
   - 凸轮曲线驱动碓头上下运动
   - 高转速时缓冲弹簧介入：`F = -k·x·(1+10x)`

2. **颗粒破碎模型**
   - Weibull分布破碎概率
   - Bond功指数计算
   - 含水率双因子修正：`exp(-8Δmc) × (1-2.5Δmc)`

3. **能效计算**
   - 实时动能：`E = 0.5 × m × v²`
   - 冲击功转化效率
   - 粒度分布演化

### 典型使用场景

#### 场景1: 不同谷物粉碎效率对比

```bash
# 终端1: 水稻
python simulator.py --device mill-rice --grain rice --speed 25

# 终端2: 玉米
python simulator.py --device mill-corn --grain corn --speed 25

# 终端3: 小麦
python simulator.py --device mill-wheat --grain wheat --speed 25

# 在Grafana中对比三个设备的效率指标
```

#### 场景2: 转速-效率曲线测试

```bash
# 测试不同转速下的效率
for speed in 15 20 25 30 35 40; do
    python simulator.py --device mill-test \
        --grain rice \
        --speed $speed \
        --duration 300  # 运行5分钟
    sleep 60  # 冷却时间
done
```

#### 场景3: 含水率影响分析

```bash
# 测试不同含水率
for moisture in 0.10 0.12 0.14 0.16 0.18 0.20; do
    python simulator.py --device mill-moisture \
        --grain rice \
        --moisture $moisture \
        --duration 600
done
```

---

## 监控与指标

### Prometheus 指标清单

#### 核心业务指标

| 指标名称 | 类型 | 说明 |
|----------|------|------|
| `sensor_data_received_total` | Counter | 接收传感器数据总数 |
| `dynamics_calculations_total` | Counter | 动力学计算次数 |
| `crushing_analyses_total` | Counter | 粉碎分析次数 |
| `alerts_triggered_total` | Counter | 告警触发总数 |
| `database_writes_total` | Counter | 数据库写入次数 |

#### 性能指标 (Gauge)

| 指标名称 | 说明 |
|----------|------|
| `water_wheel_speed_rpm` | 水轮转速 |
| `pounding_force_newtons` | 舂捣力 |
| `pestle_position_meters` | 碓头位置 |
| `pestle_velocity_mps` | 碓头速度 |
| `grain_particle_size_mm` | 颗粒尺寸 |
| `crushing_efficiency_ratio` | 粉碎效率 |
| `buffer_spring_compression_m` | 缓冲弹簧压缩量 |

#### 耗时指标 (Histogram)

| 指标名称 | 说明 |
|----------|------|
| `dynamics_calculation_duration_seconds` | 动力学计算耗时 |
| `crushing_analysis_duration_seconds` | 粉碎分析耗时 |
| `database_write_duration_seconds` | 数据库写入耗时 |
| `http_request_duration_seconds` | HTTP请求耗时 |
| `mqtt_publish_duration_seconds` | MQTT发布耗时 |

### 关键告警规则（建议配置）

1. **水轮转速异常**
   - 条件：`water_wheel_speed_rpm > 45` 持续5分钟
   - 级别：Critical

2. **舂捣力超限**
   - 条件：`pounding_force_newtons > 800` 持续1分钟
   - 级别：Warning

3. **颗粒尺寸异常**
   - 条件：`grain_particle_size_mm > 6` 持续10分钟
   - 级别：Warning

4. **系统处理延迟**
   - 条件：`histogram_quantile(0.95, rate(dynamics_calculation_duration_seconds_sum[5m])) > 0.1`
   - 级别：Warning

---

## ClickHouse配置说明

### 存储架构

```
┌──────────────────────────────────────────────────────────────┐
│                    MergeTree 存储引擎                         │
│                                                              │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐       │
│  │  Hot Volume  │  │  Warm Volume │  │  Cold Volume │       │
│  │  (SSD)       │  │  (HDD)       │  │  (Object)    │       │
│  │  0-7 天      │  │  7-30 天     │  │  30-90 天    │       │
│  │  压缩: ZSTD  │  │  压缩: LZ4   │  │  压缩: LZ4HC │       │
│  └──────┬───────┘  └──────┬───────┘  └──────────────┘       │
│         │                 │                                  │
│         ▼                 ▼                                  │
│  ┌───────────────────────────────────────────────┐           │
│  │  TTL 生命周期自动管理 (自动迁移/删除)            │           │
│  └───────────────────────────────────────────────┘           │
└──────────────────────────────────────────────────────────────┘
```

### 数据保留策略

| 数据粒度 | 保留时间 | 存储介质 | 压缩算法 |
|----------|----------|----------|----------|
| 原始数据 (1s) | 7天 | SSD | ZSTD (level 1) |
| 5分钟聚合 | 30天 | HDD | LZ4 |
| 15分钟聚合 | 90天 | HDD | LZ4 |
| 1小时聚合 | 永久 | HDD | LZ4 |
| 1天聚合 | 永久 | HDD | LZ4 |

### 多级降采样配置

系统通过物化视图实现4级自动降采样：

1. **5分钟粒度** (`sensor_data_5m`)
   - 平均转速、P95舂捣力、粒度分布
   - 物化视图: `sensor_data_5m_mv`

2. **15分钟粒度** (`sensor_data_15m`)
   - 基于5分钟数据二次聚合
   - 物化视图: `sensor_data_15m_mv`

3. **1小时粒度** (`sensor_data_1h`)
   - 小时级统计汇总
   - 物化视图: `sensor_data_1h_mv`

4. **1天粒度** (`sensor_data_1d`)
   - 日报表，效率分析
   - 物化视图: `sensor_data_1d_mv`

### 专用汇总表

- **`efficiency_daily`** - 每日粉碎效率统计
- **`alerts_daily`** - 每日告警统计

### 关键查询示例

```sql
-- 查询近24小时效率趋势
SELECT
    timestamp,
    avg_crushing_efficiency,
    avg_water_wheel_speed
FROM sensor_data_1h
WHERE device_id = 'mill-001'
  AND timestamp > now() - INTERVAL 24 HOUR
ORDER BY timestamp;

-- 查询P95舂捣力日分布
SELECT
    toStartOfHour(timestamp) AS hour,
    p95_pounding_force
FROM sensor_data_1h
WHERE device_id = 'mill-001'
  AND timestamp > today()
ORDER BY hour;

-- 跨设备效率对比
SELECT
    device_id,
    avg(avg_crushing_efficiency) AS avg_efficiency,
    max(p95_pounding_force) AS max_force
FROM sensor_data_1d
WHERE timestamp > today() - INTERVAL 7 DAY
GROUP BY device_id
ORDER BY avg_efficiency DESC;
```

---

## 前端优化

### Gzip / Brotli 压缩

Nginx配置了完整的静态资源压缩策略：

- **压缩级别**: Gzip 6, Brotli 6
- **触发阈值**: 文件 > 1KB
- **压缩类型**:
  - 文本类: HTML, CSS, JS, JSON, XML
  - 字体: TTF, OTF, WOFF2
  - 图片: SVG, ICO
  - WebAssembly

- **预压缩**: Docker构建阶段自动预压缩所有静态资源
- **`gzip_static`**: 优先使用预压缩文件，避免运行时压缩开销

### 缓存策略

| 资源类型 | 缓存策略 | 说明 |
|----------|----------|------|
| HTML | `no-cache` | 每次验证，保持最新 |
| JS/CSS/图片 | `immutable, max-age=1y` | 文件名含hash，永久缓存 |
| 字体 | `immutable, max-age=1y` | 不变资源 |
| API响应 | `no-store` | 动态数据不缓存 |

### 安全头

```
X-Content-Type-Options: nosniff
X-Frame-Options: SAMEORIGIN
X-XSS-Protection: 1; mode=block
Referrer-Policy: no-referrer-when-downgrade
```

---

## 故障排查

### 常见问题

#### 1. Rust后端无法连接ClickHouse

```bash
# 检查ClickHouse健康状态
docker compose ps clickhouse
docker compose logs clickhouse

# 手动测试连接
docker compose exec rust-backend wget -qO- http://clickhouse:8123/?query=SELECT+1
```

#### 2. MQTT消息无法接收

```bash
# 检查EMQX状态
docker compose exec mqtt-broker emqx_ctl status

# 查看订阅列表
docker compose exec mqtt-broker emqx_ctl subscriptions list

# 手动测试MQTT
docker run --rm --network watermill_default \
    eclipse-mosquitto mosquitto_sub -h mqtt-broker -t 'watermill/#' -v
```

#### 3. Prometheus无数据

```bash
# 检查目标状态
curl http://localhost:9090/api/v1/targets | jq '.data.activeTargets[] | {job, scrapeUrl, health}'

# 手动拉取指标
curl http://rust-backend:9090/metrics
```

#### 4. 前端页面显示异常

```bash
# 检查Nginx日志
docker compose logs frontend

# 检查Gzip是否生效
curl -I -H "Accept-Encoding: gzip" http://localhost:8081/js/main.js
```

### 日志位置

| 服务 | 日志路径 |
|------|----------|
| Rust Backend | `docker compose logs rust-backend` |
| ClickHouse | `clickhouse/logs/` |
| EMQX | `docker compose logs mqtt-broker` |
| Nginx | `docker compose logs frontend` |
| Simulator | `docker compose logs sensor-simulator` |

### 性能调优建议

1. **ClickHouse**: 调整 `max_memory_usage` 和 `max_threads`
2. **Rust**: 设置 `RUSTFLAGS="-C target-cpu=native"` 重新编译
3. **Nginx**: 根据CPU核数调整 `worker_processes`
4. **系统**: 调整 `net.core.somaxconn` 和 `fs.file-max`

---

## 项目结构

```
watermill-system/
├── backend/                    # Rust后端
│   ├── src/
│   │   ├── main.rs            # 主入口
│   │   ├── metrics.rs         # Prometheus指标
│   │   ├── dtu_receiver.rs    # 数据采集
│   │   ├── dynamics_simulator.rs  # 动力学仿真
│   │   ├── crushing_analyzer.rs   # 粉碎分析
│   │   ├── alarm_mqtt.rs      # 告警推送
│   │   ├── database_writer.rs # 数据库写入
│   │   └── messages.rs        # 消息定义
│   ├── config/                # JSON配置文件
│   ├── Dockerfile             # 多阶段构建
│   └── Cargo.toml
├── frontend/                   # 前端
│   ├── js/
│   │   ├── water_hammer_3d.js # 3D渲染
│   │   ├── efficiency_panel.js # 效率面板
│   │   └── particles.js       # GPU粒子
│   ├── css/
│   ├── index.html
│   ├── nginx.conf             # Gzip压缩配置
│   └── Dockerfile
├── simulator/                  # 传感器模拟器
│   ├── simulator.py           # 主程序 (6种谷物)
│   ├── requirements.txt
│   └── Dockerfile
├── clickhouse/                 # ClickHouse配置
│   ├── config.xml             # 压缩/监控配置
│   └── init.sql               # 降采样/TTL配置
├── docker/                     # 监控配置
│   ├── prometheus/
│   │   └── prometheus.yml
│   └── grafana/
│       └── provisioning/
├── docker-compose.yml         # 服务编排
├── .env.example               # 环境变量示例
├── .gitignore
└── README.md
```

---

## 许可证

MIT License
