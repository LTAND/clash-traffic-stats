<p align="center">
  <img src="assets/brand/logo.svg" width="80" height="80" alt="Clash Traffic Stats Logo" />
</p>

<h1 align="center">Clash 应用与域名流量统计 (Clash Traffic Stats)</h1>

<p align="center">
  轻量级原生 Windows 桌面客户端（Rust + 长桥 <code>gpui-kit</code> + 内置 SQLite WAL）<br/>
  实时统计日 / 周 / 月应用与域名代理、直连流量，一键复制 Clash 分流规则。
</p>

<p align="center">
  <strong>简体中文</strong> · <a href="README_EN.md">English</a> · <a href="docs/RELEASE.md">发布与打包规范</a> · <a href="CHANGELOG.md">更新日志</a>
</p>

---

## 核心特性

- **原生极致性能**：Rust + Longbridge `gpui-kit 1.1.0` GPU 渲染，内置 `rusqlite`（SQLite WAL），**无需安装 Python 或浏览器环境**。
- **双通道颜色语义**：**蓝色** = 消耗机场套餐的代理流量，**绿色** = 国内免流直连流量；第 3 张 KPI 卡片集成实时交互 `PieChart` 环形图与蓝绿圆点图例。
- **变高虚拟滚动表格**：主行 `50px` 舒展排版，展开域名子行 `32px` 紧凑树形细线无缝贯通；支持 **全部展开 / 全部收起**、表头排序、关键字搜索、代理/直连筛选。
- **一键复制 Clash 规则**：快速生成 `PROCESS-NAME` / `DOMAIN` / `IP-CIDR` 直连或拦截规则。
- **中英双语 & 深浅色主题**：标题栏一键切换 **`中文 / EN`**（同步实时更新系统托盘菜单与提示文字）与深浅色主题，偏好持久化至 `settings.json`。
- **内置使用指南**：点击标题栏「指南」打开侧边栏，查看快速上手、图例说明、当前探测 API 地址、便携/安装模式与一键复制数据库路径。
- **严格隐私与安全**：100% 本地存储、零遥测、不上传云端；采集器强制仅允许本机回环地址（`127.0.0.1` / `localhost` / `::1`），自动跳过 `REJECT` 连接。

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
desktop/                 # Rust + gpui-kit 原生桌面客户端
  assets/                # 嵌入资源 (logo.svg / icon.ico / tray-32.rgba / app.rc)
  packaging/installer.nsi# 双语免提权 NSIS 安装脚本
  scripts/               # 资产生成、着色器编译、热重载与 Windows 打包脚本
  src/                   # 核心采集、SQLite、i18n、设置与 UI 组件
scripts/release.ps1      # 版本号同步与校验工具
.github/workflows/       # GitHub Actions 自动构建发布工作流
docs/RELEASE.md          # 发布与打包说明（中英双语）
```
