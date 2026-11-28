# A股热点脉冲终端

Windows 桌面端的 A 股实时热点监控终端。使用东方财富公开行情，把市场全景、板块热度、涨停/炸板、大涨个股、5 分钟异动和历史回放放在一个界面里。

## 下载 1.0.1

- [GitHub Release v1.0.1](https://github.com/LastTrainKing/a-share-pulse-terminal/releases/tag/v1.0.1)
- 直接安装：[A-Share-Pulse-Terminal-1.0.1-x64-setup.exe](https://github.com/LastTrainKing/a-share-pulse-terminal/releases/download/v1.0.1/A-Share-Pulse-Terminal-1.0.1-x64-setup.exe)
- 免安装：[A-Share-Pulse-1.0.1-portable.exe](https://github.com/LastTrainKing/a-share-pulse-terminal/releases/download/v1.0.1/A-Share-Pulse-1.0.1-portable.exe)
- 完整发布包（安装包 + 免安装版 + 源码 + 上下文 + 校验和）：[A-Share-Pulse-1.0.1-Release-Bundle.zip](https://github.com/LastTrainKing/a-share-pulse-terminal/releases/download/v1.0.1/A-Share-Pulse-1.0.1-Release-Bundle.zip)

安装包未代码签名，Windows 可能提示“未知发布者”。

## 核心特性

- 七大页面：市场全景驾驶舱、板块热度、涨停专题、大涨专题、5 分钟异动、历史回放、设置中心。
- 真实东方财富行情，不登录、不交易、不上传用户数据。
- 界面刷新默认 6 秒、最低 6 秒；全市场 60 页约 20 秒一轮。
- 30 天日级历史 + 本机分钟精确采样；缺失数据明确标注，不伪造。
- Tauri 2 + React 18 + TypeScript + Rust + SQLite + NSIS。

## 源码与上下文

- 源码：[`Source/`](Source/)
- 项目上下文、历史分钟边界、可复用的项目级提示词：[`Source/PROJECT_CONTEXT.md`](Source/PROJECT_CONTEXT.md)
- 技术架构：[`Source/docs/技术架构.md`](Source/docs/技术架构.md)
- 测试报告：[`Source/docs/测试报告.md`](Source/docs/测试报告.md)
- 版本记录：tag `v1.0.1`

## 数据边界

免费公开接口可以补齐指数/板块最近约 5 个交易日的 1 分钟数据；不能补齐过去每分钟的全市场涨跌家数、板块内上涨家数和完整 5 分钟异动因子。因此本项目只做“30 天日级完整 + 近 5 日板块/指数部分回填 + 本机精确采样”，不把缺口填 0 或推测值。

## 校验

```text
安装包  B46E84FEA17EE0BF2F479BF536422830AD2339CF5551DA08CD6763AFB4589FB9
主程序  989AC0CCB19D54969E8772C863E92AE1B7AF7589CAF500EABD258DE98A85B1B7
```

完整校验和见 Release 的 `SHA256SUMS-1.0.1.txt`。

## 构建

```powershell
cd Source
npm install
npm test
.\scripts\test-backend.ps1
npm run tauri build -- --bundles nsis
```

## 许可

MIT，详见 [`Source/LICENSE`](Source/LICENSE)。