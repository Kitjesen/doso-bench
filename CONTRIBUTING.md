# 协作开发指南

欢迎一起完善 **DOSO Bench**。为了方便多人并行开发、减少合并冲突，建议按模块分工并使用分支 + PR 协作。

## 本地开发循环

```bash
# 1. 启动服务（开发态）
cargo run --bin motion-bench
```

- **改前端（`frontend/`）**：后端直接从磁盘提供静态文件，修改 `index.html` / `styles.css` / `app.js` 后**刷新浏览器即刻生效**，无需重新编译 Rust。
- **改后端（`src/`）**：重新运行 `cargo run --bin motion-bench`，提交前执行 `cargo check --all-targets && cargo test`。
- **重置本地演示数据**：删除 `data/bench_store.json` 后重启，会自动从 `data/seed_store.json` 重新生成干净状态。

## 推荐模块分工

| 模块 | 路径 | 典型迭代方向 |
| --- | --- | --- |
| 前端交互与可视化 | `frontend/` | 折叠策略树体验、筛选器、雷达/帕累托/DAG 图表、移动端适配 |
| Rust 后端与评测流 | `src/` | 用户鉴权、PostgreSQL/SQLite 替换、真实评测指标入库、WebSocket 推送 |
| 仿真评测节点 | `worker/worker_agent.py` | 接入 MuJoCo / Isaac Lab 无头批量评估、真实视频渲染上传 OSS |
| 赛道与评分标准 | `docs/ARCHITECTURE_AND_SPEC.md`、`data/seed_store.json` | 新增运动赛道、调整权重与安全门禁阈值 |
| 云端部署 | `deploy/aliyun/` | 阿里云 ECS + ECI 弹性调度、HTTPS 证书、对象存储签名 URL |

## 分支与提交规范

1. 从 `main` 切功能分支：`git checkout -b feat/your-feature` 或 `fix/your-bug`。
2. 保持 PR 聚焦单一改动；CI 会自动运行 `cargo check` 与 `cargo test`。
3. 如需更新团队共享的基准赛道或默认数据，请修改 `data/seed_store.json`，不要提交 `data/bench_store.json`。
