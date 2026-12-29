<p align="center">
  <img src="assets/brand/logo.svg" width="80" height="80" alt="Clash Traffic Stats Logo" />
</p>

<h1 align="center">Clash 应用与域名流量统计 (Clash Traffic Stats)</h1>

<p align="center">
  轻量级原生跨平台桌面客户端（Rust + 长桥 <code>gpui-kit</code> + 内置 SQLite WAL）<br/>
  支持 <strong>Windows / macOS / Linux</strong>，实时统计日 / 周 / 月应用与域名代理、直连流量，一键复制 Clash 分流规则。
</p>

<p align="center">
  <a href="https://github.com/LTAND/clash-traffic-stats/blob/main/LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT" /></a>
  <a href="https://github.com/LTAND/clash-traffic-stats/releases/latest"><img src="https://img.shields.io/github/v/release/LTAND/clash-traffic-stats?include_prereleases&amp;label=release" alt="Latest Release" /></a>
  <a href="https://github.com/LTAND/clash-traffic-stats/actions/workflows/ci.yml"><img src="https://img.shields.io/badge/CI-Windows%20%7C%20macOS%20%7C%20Linux-2563EB.svg" alt="CI Platforms" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64%20%7C%20macOS%20arm64%2Fx64%20%7C%20Linux%20x64-059669.svg" alt="Platforms" />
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

- **原生极致性能**：Rust + Longbridge `gpui-kit 1.1.0` GPU 渲染（Windows D3D11 / macOS Metal / Linux Vulkan），内置 `rusqlite`（SQLite WAL），**无需安装 Python 或浏览器环境**。
- **跨平台原生集成**：
  - **Windows**：Win32 单实例、注册表开机静默自启、WinHTTP 在线检查更新、PE 文件描述解析。
  - **macOS**：`flock` + Unix Socket 单实例、`LaunchAgent` 自启、`.app` `Info.plist` 应用名解析、自动支持 Clash Verge Unix Socket 控制器、Dock 点击重新唤起窗口。
  - **Linux**：`flock` + Unix Socket 单实例、XDG autostart、`.desktop` 应用名解析、纯 Rust D-Bus `ksni` 系统托盘（无 GTK 主循环冲突）、兼容 AppImage `.portable` 锚点。
- **双通道颜色语义**：**蓝色** = 消耗机场套餐的代理流量，**绿色** = 国内免流直连流量；第 3 张 KPI 卡片集成实时交互 `PieChart` 环形图与蓝绿圆点图例。
- **多日堆叠柱状图点击下钻**：支持 **`今日 / 本周 / 近 7 天 / 本月 / 近 30 天 / 全部`** 预设周期切换；点击柱状图中任意一天，即可将顶部 KPI、环形图及应用/域名排名下钻至该单日视图。
- **变高虚拟滚动表格**：主行 `50px` 舒展排版，展开域名子行 `32px` 紧凑树形细线无缝贯通；支持 **全部展开 / 全部收起**、表头排序、关键字搜索、代理/直连筛选与一键复制 Clash 分流规则。
- **中英双语 & 深浅色主题**：标题栏一键切换 **`中文 / EN`**（同步实时更新系统托盘菜单与提示文字）与深浅色主题，偏好持久化至 `settings.json`。
- **严格隐私与安全**：100% 本地存储、零遥测、不上传云端；采集器强制仅允许本机回环地址（`127.0.0.1` / `localhost` / `::1` 或本机 `external-controller-unix`），自动跳过 `REJECT` 连接。

---

## 界面预览

> 以下截图均基于脱敏演示数据生成，不包含任何个人真实访问记录。

| 浅色模式 · 应用树形展开 | 深色模式 · 多日柱状图点击下钻 |
| :---: | :---: |
| ![浅色模式预览](assets/screenshots/hero-light.png) | ![深色模式与下钻预览](assets/screenshots/hero-dark.png) |

---

## 下载安装

前往 **[GitHub Releases](https://github.com/LTAND/clash-traffic-stats/releases/latest)** 下载最新版本：

| 平台 | 发行包 | 适用场景 | 默认数据存储位置 |
| :--- | :--- | :--- | :--- |
| Windows x64 | `ClashTrafficStats-vX.Y.Z-windows-x64-setup.exe` | 标准安装（免提权、双语 NSIS 向导） | `%LOCALAPPDATA%\ClashTrafficStats\` |
| Windows x64 | `ClashTrafficStats-vX.Y.Z-windows-x64-portable.zip` | 真绿色便携（含 `.portable` 标记，解压即用） | 程序同目录 `./traffic.db` 与 `./settings.json` |
| macOS Apple Silicon | `ClashTrafficStats-vX.Y.Z-macos-arm64.dmg` | M1/M2/M3/M4 拖入 `/Applications` 即用 | `~/Library/Application Support/ClashTrafficStats/` |
| macOS Intel | `ClashTrafficStats-vX.Y.Z-macos-x64.dmg` | Intel Mac 拖入 `/Applications` 即用 | `~/Library/Application Support/ClashTrafficStats/` |
| Linux x64 | `ClashTrafficStats-vX.Y.Z-linux-x64.deb` | Ubuntu 22.04+ / Debian 12+ / Mint / Deepin | `~/.local/share/ClashTrafficStats/` |
| Linux x64 | `ClashTrafficStats-vX.Y.Z-linux-x64-portable.tar.gz` | 全发行版通用便携版（含 `.portable` 标记） | 解压目录 `./traffic.db` 与 `./settings.json` |

> [!NOTE]
> **未签名开源构建与首次运行提示**
> - **Windows SmartScreen**：核对 `SHA256SUMS.txt` 一致后，点击 **「更多信息」→「仍要运行」**。
> - **macOS Gatekeeper**：发行包采用 Ad-hoc 签名（未向 Apple 公证）。若提示“已损坏”或无法验证开发者，拖入 `/Applications` 后执行一次：
>   ```bash
>   xattr -cr "/Applications/Clash Traffic Stats.app"
>   ```

---

## 快速使用

### 1. 连接 Clash Verge 外部控制
打开 **Clash Verge → 设置 → 外部控制**，确认已开启并保存（默认 `127.0.0.1:9097`；macOS / Linux 若仅开启 `external-controller-unix` 也会自动探测连接）。客户端启动后自动每 2 秒轮询采集，无需手动填写密钥。

### 2. 常用操作与命令行参数
- 点击窗口关闭按钮 `×` 会隐藏至系统托盘继续低功耗采集；右键托盘图标 → **退出** 彻底结束进程（macOS 点击 Dock 图标可重新唤起窗口）。
- 命令行支持：`--minimized`、`--db <path>`、`--self-test`、`--quit`；环境变量支持 `CLASH_STATS_DB` 与 `CLASH_VERGE_DIR`。

---

## 开发者构建与打包

### 通用步骤
```bash
# 重新生成品牌 Logo 与图标资源（SVG / PNG / ICO / ICNS，仅依赖 Python 标准库）
python3 desktop/scripts/generate_brand_assets.py

# 校验全平台版本号与 CHANGELOG（Windows PowerShell 或跨平台 pwsh）
pwsh -File scripts/release.ps1 -Check
```

### Windows
```powershell
python desktop\scripts\compile_shaders.py
cargo test --manifest-path desktop\Cargo.toml
.\desktop\scripts\package_windows.ps1
```

### macOS
```bash
# Apple Silicon（Intel 请传 --target x86_64-apple-darwin）
bash desktop/scripts/package_macos.sh --target aarch64-apple-darwin
```

### Linux (Ubuntu 22.04+)
```bash
sudo apt-get install -y --no-install-recommends \
  pkg-config libx11-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libvulkan-dev libdbus-1-dev

bash desktop/scripts/package_linux.sh
```

---

## 目录结构

```text
assets/brand/            # 统一品牌 Logo (SVG / 256px PNG)
assets/screenshots/      # 浅色/深色脱敏界面截图 (README 展示)
desktop/                 # Rust + gpui-kit 跨平台原生桌面客户端
  assets/                # 嵌入资源 (logo.svg / icon.ico / icon-256.png / AppIcon.icns / tray-32.rgba / app.rc)
  packaging/             # Windows installer.nsi / macOS Info.plist / Linux .desktop
  scripts/               # 图标生成、着色器编译、热重载与三平台打包脚本
  src/                   # 采集器、SQLite、单实例 IPC、自启、更新检查、i18n 与 UI
scripts/release.ps1      # 跨平台版本同步与校验脚本
.github/workflows/       # 三平台 CI 门禁 (ci.yml) 与 Release 发布矩阵 (release.yml)
docs/RELEASE.md          # 中英双语发布与打包规范
```

---

## 开源协议与贡献

- **许可证**：基于 [MIT License](LICENSE) 开源。
- **贡献**：欢迎提交 Issue 与 PR，详见 [CONTRIBUTING.md](CONTRIBUTING.md)。
- **安全披露**：请勿在公开 Issue 披露漏洞，详见 [SECURITY.md](SECURITY.md)。
