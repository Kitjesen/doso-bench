# DOSO Bench

四足 / 轮足机器人运动策略基准评测、版本演化对比与盲测竞技平台（Rust + 原生前端）。

## 核心特性

- **三层可折叠策略系谱榜单**：按运动赛道与策略血缘自动聚类，内嵌 SVG 演化微曲线、版本演进树、六维微缩条与零跳转行内详情（支持按策略 / 平铺切换与亮暗双主题）。
- **版本量化对比与谱系 DAG**：支持任意两版六维雷达重叠、分项增量、逐场景回归（新修好 / 退化 / 未过）与演化路径图。
- **匿名盲测 Elo 竞技**：双屏盲测投票、快捷键 `A / S / F / D / N` 与实时观感 Elo 榜单。
- **场景题库与策略提交队列**：支持按套件与状态检索基准场景、网页/CLI 提交流水线、失败难例导出、真机战绩回填与飞书/钉钉群战报推送。
- **独立运行与阿里云部署**：纯 Rust 单二进制（Axum + Tokio），内置 8 赛道 / 33 模型初始演示数据（`data/seed_store.json`），克隆即跑，附带 Docker / Nginx / 阿里云 ECI 部署模板。

## 快速开始

需要 Rust 1.85+（支持 Edition 2024）。

```bash
git clone https://github.com/Kitjesen/doso-bench.git
cd doso-bench
cargo run --bin motion-bench
```

浏览器打开 `http://127.0.0.1:8788`。

> 首次启动会自动从 `data/seed_store.json` 生成本地运行态 `data/bench_store.json`（已被 `.gitignore` 忽略），本地测试投票或上传不会污染 Git 工作区。

### 生产构建

```bash
cargo build --release
./target/release/motion-bench
```

### 命令行工具（`doso-bench`）

```bash
# 查看排行榜
cargo run --bin doso-bench -- board --limit 10

# 对比两个版本
cargo run --bin doso-bench -- diff loco_v0.0.10b_m1500 loco_elbow_v0.5.8_m2000

# 上传策略包并等待入榜
cargo run --bin doso-bench -- submit ./policy.tar.gz \
  --track locomotion --version v0.5.9 --author 你的名字 --parent loco_elbow_v0.5.8_m2000 --wait
```

## 目录结构

```text
├── src/
│   ├── main.rs          # Axum Web API、静态资源与 Range 媒体服务
│   ├── store.rs         # 数据加载、种子初始化与原子持久化
│   ├── models.rs        # 赛道、策略、门禁、场景与评测任务数据结构
│   ├── evaluator.rs     # 策略包校验（SHA256 / tar.gz）与异步评测状态机
│   ├── elo.rs           # 盲测 Elo 重算引擎
│   └── cli.rs           # 原生 CLI 提交客户端 (doso-bench)
├── frontend/
│   ├── index.html       # 单页结构
│   ├── styles.css       # 极简细线暗/亮双主题样式
│   └── app.js           # 可折叠策略系谱、雷达/帕累托/DAG 与交互逻辑
├── data/
│   └── seed_store.json  # 内置 8 赛道 / 33 模型初始数据
├── worker/
│   └── worker_agent.py  # 远程仿真评测节点拉取与回传代理
├── deploy/aliyun/       # 多阶段 Dockerfile、docker-compose、Nginx 与 ECI 配置
└── docs/
    └── ARCHITECTURE_AND_SPEC.md
```

## 常用环境变量

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| `MOTION_BENCH_HOST` | `127.0.0.1` | 监听地址（容器部署设为 `0.0.0.0`） |
| `MOTION_BENCH_PORT` | `8788` | 监听端口 |
| `MOTION_BENCH_DATA_DIR` | `./data` | 运行态数据与上传包存储目录 |
| `MOTION_BENCH_WORKER_TOKEN` | `dev-local-worker-token` | 远程 Worker 鉴权密钥（生产环境务必覆盖） |
| `MOTION_BENCH_WORKSPACE` | 未设置 | 可选，挂载外部本地训练工程目录以展示本地录屏与三维资源 |

## 协作开发

详见 [CONTRIBUTING.md](CONTRIBUTING.md)。
