# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.6.0] - 2026-12-29

### Added / 新增
- Native **macOS** (`arm64` Apple Silicon & `x64` Intel `.dmg`) and **Linux** (`x64` `.deb` & `portable.tar.gz`) desktop client support powered by `gpui-kit 1.1.0`. / 新增原生 **macOS**（Apple Silicon `arm64` 与 Intel `x64` 独立 `.dmg`）和 **Linux**（`x64` `.deb` 与通用 `portable.tar.gz`）桌面端支持。
- Cross-platform integration: Unix `flock` + Domain Socket single-instance IPC (with macOS `SUN_LEN` path guard), macOS `LaunchAgent` & Linux XDG autostart, pure-Rust D-Bus `ksni` Linux system tray (zero GTK main-loop conflict), `.app` `Info.plist` / `.desktop` app display name resolution, and `reqwest` (`rustls`) update checking on Unix. / 完整跨平台系统集成：Unix `flock` + Domain Socket 单实例唤醒与优雅退出、macOS `LaunchAgent` 与 Linux XDG 开机静默自启、Linux 纯 Rust D-Bus `ksni` 托盘、`.app` / `.desktop` 应用名解析及 Unix 在线检查更新。
- Zero-config `external-controller-unix` local Unix Socket collector fallback on macOS and Linux alongside loopback TCP (`127.0.0.1` / `localhost` / `::1`). / macOS 与 Linux 新增 `external-controller-unix` 本机 Unix Socket 自动探测采集支持。
- Multi-platform GitHub Actions CI (`windows-latest`, `macos-latest`, `ubuntu-22.04`) and unified 6-package Release pipeline with consolidated `SHA256SUMS.txt`. / 升级三平台 GitHub Actions CI 门禁与统一 Release 自动打包发布流水线。

### Fixed / 修复
- Fixed closing the main window (`×`) exiting the entire process instead of staying resident in the system tray (`QuitMode::Explicit`), and added macOS Dock reopen (`on_reopen`) support. / 修复点击主窗口关闭按钮（`×`）直接退出程序而非驻留系统托盘的问题，并支持 macOS 点击 Dock 图标重新唤起窗口。

## [0.5.0] - 2026-12-27

### Added / 新增
- On-demand **Check for Updates** in the Usage Guide (`WinHTTP`, zero background network calls, strict SemVer comparison, explicit error reporting, and direct jump to GitHub Releases download page). / 使用指南新增按需「检查更新」（基于 Windows 原生 WinHTTP，零后台联网，严格 SemVer 校验与显式错误提示，支持一键跳转 GitHub 下载页）。
- In-app **Report Issue** & **Copy Sanitized Diagnostics** buttons in the Usage Guide (strict GitHub URL allowlist; copies only app version, run mode, OS/arch, and collector phase with zero local paths or traffic privacy). / 使用指南新增「反馈问题」与「复制脱敏诊断信息」（严格仓库 URL 白名单校验，诊断信息不含路径与流量隐私）。

### Changed / 优化
- Optimized Windows CI & Release GitHub Actions workflows (eliminated cache poisoning via `cache-on-failure: false`, cached precompiled GPUI DXBC shaders with deterministic mtime pinning, fast-pathed preinstalled Rust toolchain & `lld-link`, cached NSIS, and consolidated Release into a single fail-fast Windows job). / 深度优化 Windows CI 与发版流水线（关闭失败写缓存防止残缺缓存中毒、独立缓存 GPUI 着色器并固定时间戳避免级联重编、复用预装 Rust 工具链与 `lld-link` 加速链接、缓存 NSIS 并合并发版为单 Job）。

### Fixed / 修复
- Updated tick check to `is_multiple_of(3)` for Rust 1.100+ Clippy compatibility. / 适配 Rust 1.100+ Clippy 的 `is_multiple_of` 规范。

## [0.1.0] - 2026-12-27

### Added / 新增
- Native Windows desktop client built with Rust + Longbridge `gpui-kit 1.1.0` + bundled SQLite WAL (`rusqlite`). / 基于 Rust + 长桥 `gpui-kit 1.1.0` + 内置 SQLite WAL 的原生 Windows 桌面客户端。
- Built-in pure-stdlib loopback HTTP/1.1 collector with anti-double-counting and strict loopback guard (`127.0.0.1` / `localhost` / `::1`). / 内置零依赖回环采集器，支持增量去重与严格本机回环安全限制。
- Variable-height virtualized table (`v_virtual_list`): spacious `50px` main rows, compact `32px` expanded domain sub-rows with seamless tree connectors, column sorting, search, filter pills, and one-click **Expand All / Collapse All**. / 原生变高虚拟滚动表格：主行 `50px`、子行 `32px` 无缝树形细线、排序/搜索/筛选与一键全部展开/收起。
- Live interactive `chart::PieChart` donut with blue/green color-coded legend for Proxy vs Direct split. / 实时交互环形图与蓝绿图例（代理 / 直连一目了然）。
- Multi-day stacked trend chart (shown on non-Today ranges) with collapsible toggle and click-to-drill-down filtering KPI cards and ranking tables to a single day. / 多日代理/直连堆叠趋势柱状图（支持收起/展开与点击下钻单日排名）。
- Native Win32 window title synced live with Chinese/English language toggle (taskbar, Alt+Tab, and Task Manager). / 原生 Windows 任务栏与 Alt+Tab 窗口标题实时同步中英文。
- Full Chinese / English (`中文 / EN`) UI + live system tray menu localization, persisted in `settings.json`. / 完整中英双语界面与系统托盘实时切换，偏好持久化至 `settings.json`。
- Unified custom brand logo (`logo.svg`, `logo-256.png`, multi-size `icon.ico`, `tray-32.rgba`) embedded into the Windows executable via `build.rs`. / 统一品牌 Logo 与多尺寸 Windows EXE/窗口/托盘图标。
- Built-in **Usage Guide** side sheet with live controller detection, storage mode badge, and one-click copy DB path. / 内置使用指南侧边栏（实时 API 地址、便携/安装模式标识、一键复制数据库路径）。
- True `.portable` mode vs installed `%LOCALAPPDATA%\ClashTrafficStats\traffic.db` mode, plus SnapShake-style NSIS installer, portable ZIP packager, `scripts/release.ps1`, and GitHub Actions release workflow. / 支持便携/安装双模式，提供类 SnapShake 的 NSIS 安装包、便携 ZIP 打包脚本、版本校验脚本与 GitHub Actions 自动发版流程。

### Fixed / 修复
- Fixed Windows `TitleBar` drag-region swallowing clicks on right-side buttons (`autostart-switch`, `btn-refresh`, `btn-theme`, `btn-guide`, `btn-lang`). / 修复 Windows 标题栏拖拽区域吞掉右侧按钮点击事件的问题。
- Separated statistical date range (moved next to range tabs) from collector heartbeat timestamp (moved to footer). / 将统计日期区间移至周期标签右侧、采集心跳时间移至底栏，避免标题栏混杂。
