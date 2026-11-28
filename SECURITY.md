# Security Policy

## Supported Versions

| Version | Supported |
|---|---|
| 1.0.x | ✅ |

## Reporting a Vulnerability

请勿在公开 Issue 中披露可利用细节。请通过 GitHub Security Advisory 或维护者私下渠道报告，包含：

- 受影响版本与操作系统
- 复现步骤 / PoC
- 影响面（数据泄露、拒绝服务、代码执行等）
- 是否已公开

我们会在 7 个工作日内确认并回复；修复后发布补丁版本并在 CHANGELOG 记录。

## Scope

本软件仅访问东方财富公开行情接口，不处理账号、交易、支付数据。重点关注：

- Tauri command 参数注入 / 路径穿越
- SQLite 注入
- 恶意 CSV 导出路径
- 依赖供应链
- 安装包完整性与签名

## Known Limitations

- 安装包未代码签名，SmartScreen 可能提示未知发布者。
- 免费行情接口可能延迟或中断，数据状态会标注，不构成投资建议。
