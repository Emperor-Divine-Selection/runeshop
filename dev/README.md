# 本地开发

先安装：

```bash
cargo install cargo-watch --locked
```

`cargo-watch` 不是热重载：文件变化 → 重新编译 → 重启进程。重启期间有短暂空窗。

## 启动全部服务

```bash
docker compose up -d
./dev/run.sh
```

按依赖顺序启动：

```
identity :50051 → catalog :50052 → gateway :8080
```

Ctrl+C 会一起停掉三个 watcher。

## 单独启动

```bash
./dev/identity.sh
./dev/catalog.sh
./dev/gateway.sh
```

## 注意

- gateway 启动失败会自动重试，等 identity 就绪
- operator 前端需要另外启动 Caddy 代理（见 AGENTS.md §17.1）
- 如果端口被旧的 `cargo run` 占用，先停掉旧进程

## 停止

```bash
./dev/stop.sh
```

会停掉 `dev/run.sh`、三个 cargo-watch 和三个服务进程。
