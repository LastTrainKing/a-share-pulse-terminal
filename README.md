# A股热点脉冲终端 · A-Share Pulse

面向个人研究者的 A 股热点轮动监控桌面终端。实时采集东方财富公开行情，计算板块热度、涨幅分与 5 分钟异动分，追踪涨停 / 炸板 / 触板 / 大涨个股，保留本地交易日历史，并以深空液态玻璃 UI 呈现。

> 行情研究工具，不构成任何投资建议。数据来自第三方公开接口，可能延迟、缺失或中断，请以交易所与券商行情为准。

## 功能

- **市场全景驾驶舱**：涨跌家数、涨停 / 跌停 / 炸板 / 触板、涨幅 > 5% / > 8%、两市成交额、五大指数；六类 TOP10 榜单、排名时间轴、资金活跃度矩形树图、异动时间线。
- **板块热度**：行业 / 概念 / 地域 1089 个板块，热度分 H、涨幅分 P、综合分 S、异动分 M，支持中文 / 拼音全拼 / 首字母搜索、排序、自选、CSV 导出。
- **涨停专题**：封板 / 炸板双池、连板阶梯、首封 / 最后封板时间、开板次数、封单、所属行业。
- **大涨专题**：默认 ≥ 8% 阈值，封板 ∪ 触板回落 ∪ 其他大涨股，按行业分组、搜索、排序、CSV。
- **5 分钟异动**：成交额增量、涨幅变化、上涨家数变化、涨停数变化与领涨贡献的可解释加权模型，含选中板块分钟曲线。
- **历史回放**：交易日落盘、市场宽度曲线、分钟滑块、板块快照、涨停 / 炸板池、事件流。
- **设置中心**：刷新频率、网络策略（极速 / 标准 / 节能）、阈值、权重、存储备份恢复、主题、托盘、日志。

## 技术栈

Tauri 2 · React 18 · TypeScript 5 · Vite 5 · Zustand · ECharts 5 · pinyin-pro · Rust stable · Tokio · Reqwest(rustls) · SQLite(rusqlite bundled) · tracing。

## 快速开始（开发）

前置：Node.js ≥ 20、Rust stable、WebView2 Runtime、Windows 10/11 x64。

```powershell
cd Source
npm install
npm run tauri dev
```

仅前端：

```powershell
npm run dev      # http://localhost:1420
npm test         # Vitest，6 项
npm run build
```

仅后端：

```powershell
cd src-tauri
cargo check
cargo test       # MSVC 可直接运行；GNU 工具链见下方说明
cargo build --release
```

GNU 工具链的测试壳缺少 Common Controls v6 清单，直接 `cargo test` 可能报 `0xc0000139`。使用仓库根目录脚本可自动补清单并运行 13 项用例；脚本须在纯 ASCII 路径的源码副本中运行（中文路径会使 windres 读取图标失败）：

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\test-backend.ps1
```

## 构建 Windows 安装包

```powershell
cd Source
npm run tauri build -- --bundles nsis
```

产物：

- `src-tauri/target/release/a-share-pulse.exe`（需同目录 `WebView2Loader.dll`）
- `src-tauri/target/release/bundle/nsis/A股热点脉冲终端_1.0.1_x64-setup.exe`

> 本项目在无 Visual Studio 的机器上使用 `stable-x86_64-pc-windows-gnu` 工具链构建；完整的环境变量、中文路径限制与 w64devkit 配置见 [docs/开发说明.md](docs/开发说明.md)。若使用 MSVC 工具链，可忽略该节。

## 数据与目录

- 数据源：东方财富 `push2` / `push2ex` / `push2his` 公开接口，详见 [docs/数据接口说明.md](docs/数据接口说明.md)。
- 本地数据：`%APPDATA%\com.pulse.ashare.terminal\market.db`（SQLite WAL），日志在同目录 `logs/`。
- 保留 30 个交易日；收盘后清理并压缩。备份 / 恢复在设置中心完成。

## 文档

| 文档 | 内容 |
|---|---|
| [开发说明](docs/开发说明.md) | 环境、构建、目录、调试、发布 |
| [使用说明](docs/使用说明.md) | 安装、七大页面、状态标签、常见问题 |
| [技术架构](docs/技术架构.md) | 分层、模块、采集调度、事件流 |
| [数据接口说明](docs/数据接口说明.md) | 端点、字段、频率、限制、降级 |
| [算法说明](docs/算法说明.md) | 涨停价、状态机、热度 / 涨幅 / 异动、持续性 |
| [数据库说明](docs/数据库说明.md) | 表结构、采样、保留、备份 |
| [安全说明](docs/安全说明.md) | 数据边界、依赖、日志、已知风险 |
| [测试报告](docs/测试报告.md) | 命令、输出、实测结果、已知问题 |
| [项目上下文与复现提示词](PROJECT_CONTEXT.md) | 产品目标、数据边界、历史分钟限制、可复用提示词 |

## 目录

```
Source/
├── src/                 React 前端（pages / components / charts / stores / styles）
├── src-tauri/           Rust 后端（collector / datasource / metrics / storage / state / commands）
├── docs/                开发与验收文档（含 assets 截图）
├── scripts/             测试辅助脚本与清单资源
└── dist/                前端生产构建（npm run build 生成，不随源码交付）
```

## 许可

MIT，见 [LICENSE](LICENSE)。

## 致谢

东方财富公开行情接口、Tauri、React、ECharts、pinyin-pro 及 Rust 社区。
