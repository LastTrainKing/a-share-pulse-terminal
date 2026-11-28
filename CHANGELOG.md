# Changelog

All notable changes to this project will be documented in this file.
Format follows [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/), versioning follows SemVer.

## [1.0.0] - 2026-11-28

### Added

- 市场全景驾驶舱：情绪 8 项、六类 TOP10、资金活跃度树图、异动时间线、排名 bump。
- 板块热度：行业 / 概念 / 地域全量，H/P/S/M 指标、拼音搜索、自选、CSV。
- 涨停专题：封板 / 炸板池、连板阶梯、首封时间、封单、开板次数。
- 大涨专题：≥ 8% 阈值、行业分组、搜索排序导出。
- 5 分钟异动：可解释 M 模型、因子拆解、板块分钟曲线。
- 历史回放：30 交易日、宽度曲线、分钟滑块、板块快照、池、事件。
- 设置中心：刷新、网络策略、权重、阈值、存储备份恢复、主题、托盘、日志。
- Rust 采集调度：分页轮转、三主机、限流、重试、熔断、健康度。
- SQLite WAL 存储、分钟采样、30 交易日清理与 VACUUM。
- 深空液态玻璃 + 果冻动效 UI，深浅主题与 reduced-motion。
- NSIS 安装包与免安装目录。

### Fixed

- 修复 `domain::views` 模块声明缺失、类型转换、借用冲突等编译错误。
- 修复分钟表未写入板块名称导致历史快照名称空白。
- 修复重试时重复施加 60s 节流导致交易日历偶发等待一分钟。
- 修复非交易时段把启动时间写成“首封时间”、伪造封板 / 炸板事件。
- 修复不足 5 分钟基准时异动分被算成 50 分、全市场误报异动。
- 修复收盘 / 午休 / 盘前用静态 15:00 基线继续算 M、出现 60 个 54.3 分伪异动的问题；非交易时段 M 归零，异动榜仅保留 M>0 的板块。
- 修复未启用 `custom-protocol` 时 Release 仍加载 localhost 的问题。
- 修复收盘后每分钟继续写历史点、把 18:00 写进分钟序列的问题；收盘快照归到 15:00。
- 修复市场涨停数与涨停页口径不一致（统一以涨停池 `tc` 为准）。

### Known

- GNU 工具链直接 `cargo test` 的测试壳缺 Common Controls v6 清单，会报 0xc0000139；使用 `scripts/test-backend.ps1` 可 13/13 通过，MSVC 不受影响。
- 历史分时不回填首次运行之前的数据。
