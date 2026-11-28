# 贡献指南

感谢关注 A股热点脉冲终端。提交前请阅读以下约定。

## 开发流程

1. Fork 仓库，从 `main` 建分支：`feat/xxx`、`fix/xxx`、`docs/xxx`。
2. 安装依赖：`cd Source && npm install`；Rust 依赖 `cargo fetch`。
3. 修改后本地验证：
   ```powershell
   npm test
   npm run build
   cd src-tauri && cargo check && cargo test
   ```
4. 提交使用 Conventional Commits：`feat(cockpit): ...`、`fix(collector): ...`。
5. PR 描述写清动机、改动、验证命令与截图（UI 变更必须附）。

## 代码规范

- Rust：`cargo fmt`，`cargo clippy -- -D warnings`；模块单一职责，公开函数写文档注释。
- TypeScript：函数组件 + Hooks，避免 `any`；新增 DTO 先在 `types.ts` 定义。
- CSS：使用 `styles/tokens.css` 变量，不硬编码颜色；新动效放 `jelly.css` 并支持 `prefers-reduced-motion`。
- 数据字段只在 `datasource/eastmoney.rs` 映射，业务层不出现 `f62` 等原始字段。
- 不提交 `node_modules/`、`target/`、`dist/`、数据库、日志、安装包。

## 数据与算法变更

- 修改指标公式必须同步更新 `docs/算法说明.md` 与单元测试。
- 新增接口先在 `docs/数据接口说明.md` 记录 URL、字段、实测时间、限流表现。
- 禁止用随机数、静态 JSON、mock 行情冒充真实数据；测试 fixture 必须来自真实响应并注明日期。

## 提交前检查

- [ ] `npm test` 通过
- [ ] `npm run build` 通过
- [ ] `cargo check` / `cargo test` 通过（MSVC 或可用 GNU 环境）
- [ ] 无新增密钥、Cookie、个人信息
- [ ] 文档与 CHANGELOG 已更新

## 行为准则

尊重用户与贡献者，不进行人身攻击、歧视或骚扰。技术分歧用数据与复现步骤讨论。
