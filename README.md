<p align="center">
  <img src="assets/brand/logo.svg" width="80" height="80" alt="Clash Traffic Stats Logo" />
</p>

<h1 align="center">Clash 应用与域名流量统计 (Clash Traffic Stats)</h1>

<p align="center">
  轻量级原生 Windows 桌面客户端（Rust + 长桥 <code>gpui-kit</code> + 内置 SQLite WAL）<br/>
  实时统计日 / 周 / 月应用与域名代理、直连流量，一键复制 Clash 分流规则。
</p>

<p align="center">
  <a href="https://github.com/LTAND/clash-traffic-stats/blob/main/LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT" /></a>
  <a href="https://github.com/LTAND/clash-traffic-stats/releases/latest"><img src="https://img.shields.io/github/v/release/LTAND/clash-traffic-stats?include_prereleases&amp;label=release" alt="Latest Release" /></a>
  <a href="https://github.com/LTAND/clash-traffic-stats/actions/workflows/ci.yml"><img src="https://github.com/LTAND/clash-traffic-stats/actions/workflows/ci.yml/badge.svg" alt="CI Status" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-0078D4.svg" alt="Platform: Windows x64" />
</p>

<p align="center">
  <strong>简体中文</strong> · <a href="README_EN.md">English</a> · <a href="docs/RELEASE.md">发布与打包规范</a> · <a href="CHANGELOG.md">更新日志</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/hero-dark.png" />
    <source media="(prefers-color-scheme: light)" srcset="assets/screenshots/hero-light.png" />
    <img src="assets/screenshots/hero-light.png" width="100%" alt="Clash Traffic Stats 主界面预览" />
  </picture>
</p>

---

## 核心特性

- **原生极致性能**：Rust + Longbridge `gpui-kit 1.1.0` GPU 渲染，内置 `rusqlite`（SQLite WAL），**无需安装 Python 或浏览器环境**。
- **双通道颜色语义**：**蓝色** = 消耗机场套餐的代理流量，**绿色** = 国内免流直连流量；第 3 张 KPI 卡片集成实时交互 `PieChart` 环形图与蓝绿圆点图例。
- **多日堆叠柱状图点击下钻**：支持 **`今日 / 本周 / 近 7 天 / 本月 / 近 30 天 / 全部`** 预设周期切换；点击柱状图中任意一天，即可将顶部 KPI、环形图及应用/域名排名下钻至该单日视图，顶部状态胶囊与表格按钮支持一键取消筛选返回当前周期。
- **变高虚拟滚动表格**：主行 `50px` 舒展排版，展开域名子行 `32px` 紧凑树形细线无缝贯通；支持 **全部展开 / 全部收起**、表头排序、关键字搜索、代理/直连筛选。
- **一键复制 Clash 规则**：快速生成 `PROCESS-NAME` / `DOMAIN` / `IP-CIDR` 直连或拦截规则。
- **中英双语 & 深浅色主题**：标题栏一键切换 **`中文 / EN`**（同步实时更新系统托盘菜单与提示文字）与深浅色主题，偏好持久化至 `settings.json`。
- **内置使用指南**：点击标题栏「指南」打开侧边栏，查看快速上手、图例说明、当前探测 API 地址、便携/安装模式与一键复制数据库路径。
- **严格隐私与安全**：100% 本地存储、零遥测、不上传云端；采集器强制仅允许本机回环地址（`127.0.0.1` / `localhost` / `::1`），自动跳过 `REJECT` 连接。

---

## 界面预览

> 以下截图均基于脱敏演示数据生成，不包含任何个人真实访问记录。

| 浅色模式 · 应用树形展开 | 深色模式 · 多日柱状图点击下钻 |
| :---: | :---: |
| ![浅色模式预览](assets/screenshots/hero-light.png) | ![深色模式与下钻预览](assets/screenshots/hero-dark.png) |

---

## 下载安装

前往 **[GitHub Releases](https://github.com/LTAND/clash-traffic-stats/releases/latest)** 下载最新版本：

| 发行包 | 适用场景 | 数据存储位置 |
| :--- | :--- | :--- |
| `ClashTrafficStats-vX.Y.Z-windows-x64-setup.exe` | 标准安装（免提权、双语 NSIS 向导） | `%LOCALAPPDATA%\ClashTrafficStats\`（升级/卸载保留历史） |
| `ClashTrafficStats-vX.Y.Z-windows-x64-portable.zip` | 真绿色便携（含 `.portable` 标记，解压即用） | 程序同目录 `./traffic.db` 与 `./settings.json` |

> [!NOTE]
> **Windows SmartScreen 提示与 SHA-256 校验**  
> 本开源项目当前发布包未使用付费代码签名证书，首次运行时 Windows Defender SmartScreen 可能弹出“Windows 已保护你的电脑”蓝屏提示。确认文件来源于官方 Releases 并核对哈希一致后，点击 **「更多信息」→「仍要运行」** 即可（也可按下方步骤自行从源码编译）。
>
> ```powershell
> Get-FileHash .\ClashTrafficStats-vX.Y.Z-windows-x64-portable.zip -Algorithm SHA256
> # 对比 Releases 页面提供的 SHA256SUMS.txt
> ```

---

## 快速使用

### 1. 开启 Clash Verge 外部控制
打开 **Clash Verge → 设置 → 外部控制**，确认已开启并保存（默认 `127.0.0.1:9097`）。客户端启动后会自动解析配置并每 2 秒轮询采集（无需手动填写密钥）。

### 2. 两种运行模式
- **便携模式（Portable ZIP）**：解压即用，目录内包含 `.portable` 标记，数据库与设置保存在程序同目录（`./traffic.db`、`./settings.json`）。
- **安装模式（NSIS Setup）**：免提权安装到 `%LOCALAPPDATA%\Programs\ClashTrafficStats`，数据库与设置保存在 `%LOCALAPPDATA%\ClashTrafficStats\`，升级或卸载默认保留历史数据。

### 3. 常用操作
- 点击窗口右上角 `×` 隐藏至系统托盘继续低功耗采集；右键托盘图标 → **退出** 彻底结束进程。
- 点击标题栏 **自启** 开关可配置开机静默启动到托盘（`--minimized`）。
- 命令行支持：`--minimized`、`--db <path>`、`--self-test`、`--quit`、`CLASH_STATS_DB` 环境变量。

---

## 开发者构建与打包

```powershell
# 1. 重新生成品牌 Logo 与图标资源（仅依赖 Python 标准库）
python desktop\scripts\generate_brand_assets.py

# 2. 编译 GPUI DXBC 着色器（仅首次或升级 gpui 后需要）
python desktop\scripts\compile_shaders.py

# 3. 运行单元测试
cargo test --manifest-path desktop\Cargo.toml

# 4. 校验版本号与 CHANGELOG
.\scripts\release.ps1 -Check

# 5. 一键构建 + 测试 + 自检 + 生成便携 ZIP / NSIS 安装包 / SHA256SUMS.txt
.\desktop\scripts\package_windows.ps1
```

---

## 目录结构

```text
assets/brand/            # 统一品牌 Logo (SVG / 256px PNG)
assets/screenshots/      # 浅色/深色脱敏界面截图 (README 展示)
desktop/                 # Rust + gpui-kit 原生桌面客户端
  assets/                # 嵌入资源 (logo.svg / icon.ico / tray-32.rgba / app.rc)
  packaging/installer.nsi# 双语免提权 NSIS 安装脚本
  scripts/               # 资产生成、着色器编译、热重载与 Windows 打包脚本
  src/                   # 核心采集、SQLite、i18n、设置与 UI 组件
scripts/release.ps1      # 版本号同步与校验工具
.github/
  ISSUE_TEMPLATE/        # Bug / Feature 双语反馈模板
  PULL_REQUEST_TEMPLATE.md
  workflows/             # CI 门禁 (ci.yml) 与自动发布工作流 (release.yml)
docs/RELEASE.md          # 发布与打包说明（中英双语）
LICENSE                  # MIT 开源协议
CONTRIBUTING.md          # 贡献指南
SECURITY.md              # 安全政策与漏洞披露方式
```

---

## 开源协议与参与贡献

- **协议**：本项目基于 [MIT License](LICENSE) 开源。
- **参与贡献**：欢迎提交 Issue 与 Pull Request，提 PR 前请参阅 [CONTRIBUTING.md](CONTRIBUTING.md)。
- **安全反馈**：发现安全问题请勿提交公开 Issue，请按 [SECURITY.md](SECURITY.md) 通过 GitHub Security Advisories 私下联系。
