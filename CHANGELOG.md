# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.6.4] - 2027-01-01

### 中文

#### 变更
- **移除 macOS Intel（`x86_64`）打包支持**：移除 `macos-15-intel` CI/Release 矩阵、发版说明表格行与 `updater.rs` 的 Intel 资产映射；macOS 仅保留 Apple Silicon（`arm64`）原生构建，并去掉冗余 `--target` 以复用宿主机过程宏依赖。

#### 优化
- **CI 与 Release 流水线提速重构**：新增 5 秒稀疏检出 `preflight`（集成 `AGENTS.md` 隐私门禁与非 Rust 变更跳过三端虚拟机），补齐 Linux `clang + ld.lld` 快速链接与官方源精简刷新、Windows Defender 编译器进程级排除；移除 CI 重复的二次全量链接（`cargo run -- --self-test`）及 Release 双重 ThinLTO 重编译，启用 `cache-on-failure: true` 与零重压缩产物上传。

### English

#### Changed
- **Dropped macOS Intel (`x86_64`) target**: Removed the `macos-15-intel` CI/Release matrix job, download table entry, and Intel asset mapping in `updater.rs`. macOS releases now build natively for Apple Silicon (`arm64`) without redundant `--target` flags to reuse host proc-macro artifacts.

#### Improved
- **Faster CI and Release pipelines**: Added a blobless shallow `preflight` job enforcing `AGENTS.md` hygiene and skipping OS VMs for non-Rust changes, Linux `clang + ld.lld` fast linking with scoped official apt refresh, and Windows Defender compiler exclusions. Removed duplicate `--self-test` re-linking and double ThinLTO rebuilds, enabled `cache-on-failure: true`, and switched artifact uploads to zero-recompression.

## [0.6.3] - 2027-01-01

### 中文

#### 新增
- **应用内更新推送与直连升级**：启动窗口 3 秒后自动静默检查 GitHub Releases；发现新版本时推送非自动关闭通知并在标题栏「指南」左侧显示「升级 vX.Y.Z」入口，点击即可在应用内流式下载对应安装包、通过纯 Rust FIPS 180-4 SHA-256 校验 `SHA256SUMS.txt` 后直接升级（支持 Windows 安装版与便携版无窗口自替换、macOS `.dmg` 挂载以及 Linux 便携版原子替换与 `.deb` 打开），仅升级失败时提供手动下载兜底。

#### 优化
- **使用指南视觉与文案精简**：去除冗余圆角卡片套嵌、彩色语义标签与人造 `1.`–`6.` 编号，改为扁平单层 `1px` 分割线布局与 4 个清晰章节（连接与采集、界面与分流规则、托盘与本地数据、版本升级与反馈），地址与运行模式改用键值行展示，更新进度改用文字与 4px 细进度条呈现。
- **中英文发版日志分离**：`release.yml` 与 `scripts/release.ps1` 模板改为完全独立的「中文」与「English」章节，不再中英混排。

### English

#### Added
- **In-app update push and SHA-256-verified upgrades**: Silently checks GitHub Releases 3 seconds after window startup, pushes a persistent notification and a compact title-bar Upgrade button when a newer version is available, streams the matching package with redirect host allowlisting, verifies its SHA-256 against `SHA256SUMS.txt` using pure-Rust FIPS 180-4 hashing, and applies the upgrade directly across Windows (installer and self-replacing portable ZIP), macOS (`.dmg`), and Linux (atomic portable tarball swap and `.deb`). Manual browser download is kept only as an error fallback.

#### Changed
- **De-slopped Usage Guide**: Replaced nested rounded cards, decorative semantic pills, and artificial `1.`–`6.` numbering with a flat single-surface layout, hairline dividers, 4 concise unnumbered sections, quiet key-value metadata rows, and text-first upgrade progress with a 4px bar.
- **Separated bilingual release notes**: Updated `release.yml` and `scripts/release.ps1` so Chinese and English release notes render in completely separate `## 中文` and `## English` sections instead of mixed inline lines.

## [0.6.2] - 2027-01-01

### Changed / 优化
- **Zero-copy collector & borrowed JSON pipeline**: Reused 64 KiB HTTP keep-alive buffers with zero-allocation ASCII header parsing, IP-literal DNS bypass, borrowed `Cow<'a, str>` Serde deserialization (`FirstChain` single-hop visitor), in-place generation-tagged connection tracking with idle-socket fast-path, and hierarchical `PendingBatch` `&str` accumulation. / **零拷贝采集与借用式 JSON 管线**：HTTP Keep-Alive 客户端复用 64 KiB 读写缓冲区并采用零堆分配 ASCII 响应头解析与本机 IP 字面量直连；引入 `Cow<'a, str>` 借用式反序列化与 `FirstChain` 首跳访问器、连接表原地代数更新与空闲连接快速跳过，以及按日分层 `PendingBatch` 零分配累加。
- **Rollup-accelerated SQLite engine & L1 query cache**: Added backward-compatible `daily_traffic_totals`, `monthly_*`, and `total_*` rollup tables (auto-migrated via `PRAGMA user_version = 1`), single-day zero-`GROUP BY` PK queries, a Month-Complement range query planner, persistent `mmap` read-only connection with `prepare_cached`, and an 8-slot generation-keyed L1 `DashboardQueryCache` shared across window close/reopen. / **SQLite 多级预聚合引擎与 L1 快照缓存**：新增向下兼容自动迁移的日汇总、月度与全量预聚合表（`PRAGMA user_version = 1`）、单日主键直查（零临时 B 树 `GROUP BY`）与月份补集区间规划器（365 天全量查询提速 350x+，本月查询提速 27x+）；复用持久化 `mmap` 只读连接与跨窗口重开的 8 槽位代数感知 L1 快照缓存。
- **Zero-wakeup Condvar scheduling & stat-gated YAML watcher**: Replaced the 120ms collector sleep polling loop and 2s UI refresh timer with `Condvar` instant wakeups (`< 10 µs` manual flush/quit), RAII UI observer tracking (zero UI wakeups while minimized in system tray unless formatted tooltip text changes), tray tooltip deduplication, and `mtime`/`size`-gated streaming YAML prefix parsing. / **零空转 Condvar 调度与配置变更守卫**：以 `Condvar` 条件变量替代采集线程 120ms 睡眠轮询与 UI 2 秒盲刷定时器；托盘后台驻留期间零 UI 唤醒并做 Tooltip 文本幂等去重；YAML 配置改为基于 `(mtime, size)` 元数据守卫的流式前缀解析。
- **Zero-allocation 120 FPS UI virtual table & O(1) app catalog**: Pre-computed `SharedString` cell metrics, Clash rules, expand-all counters, 90-day trend bar geometry, and pre-lowercased search/sort keys outside the render loop; upgraded `app_catalog` to an O(1) `OnceLock<HashMap>` with stack ASCII lowercasing, cached macOS `.app` bundle `Info.plist` names, and tuned release codegen (`opt-level = 3`, `codegen-units = 1`). / **120 FPS 零分配虚拟表格渲染与 O(1) 应用词典**：在状态变更期预计算全部 `SharedString` 单元格文本、规则按钮、展开计数、90 天趋势柱几何参数与预小写化搜索/排序索引，彻底消除滚动帧内堆分配与锁竞争；应用词典升级为 O(1) 静态哈希索引，新增 macOS 应用包名缓存，并将 Release 编译升级为 `opt-level = 3` 与单代码生成单元。

## [0.6.1] - 2026-12-29

### Added / 新增
- Persisted UI preferences (`theme`: `system` / `light` / `dark`, default time `range`, and trend chart collapse state) in `settings.json`, plus full in-memory session state preservation across close-to-tray and window reopen. / `settings.json` 新增持久化主题偏好（跟随系统/浅色/深色）、默认统计周期与趋势图折叠状态，并在关闭窗口最小化至托盘后重新打开时完整保留筛选、搜索、排序、展开与单日下钻上下文。
- Bilingual (`中文 / EN`) built-in application catalog for 170+ Windows, macOS, and Linux processes with instant in-memory relocalization, plus fully localized collector and autostart diagnostic messages. / 内置 170+ 款三平台常见应用的中英双语词典（切换语言即时内存重映射，零数据库重查），并补齐采集器与开机自启错误诊断的完整中英文本地化。

### Changed / 优化
- Unified cross-platform `platform/` module (`windows` / `macos` / `linux`), modularized `collector/` and `ui/table_model`, replaced 150ms idle UI/registry polling with a zero-idle `async-channel` event loop, and moved SQLite dashboard queries off the UI thread with flush-generation gating and live un-flushed Today KPI overlay. / 重构统一跨平台 `platform/` 抽象层并拆分 `collector/` 与 `ui/table_model` 模块；以零空转 `async-channel` 事件驱动替代 150ms 轮询与高频注册表探测；SQLite 查询移至后台线程并按刷盘代数按需触发，同时在今日 KPI 卡片叠加未刷盘实时增量。
- Upgraded GitHub Actions CI & Release workflows to Node 24 actions (`checkout@v6`, `cache@v5`, `upload-artifact@v6`, `download-artifact@v7`), extracted shared `.github/actions/setup-windows-rust` composite action, and split macOS release packaging into a parallel native `arm64` (`macos-latest`) + `x64` (`macos-15-intel`) matrix. / 升级 CI 与发版流水线至 Node 24 Actions，抽取 Windows 公共构建缓存 Action，并将 macOS 发版拆分为 `arm64` 与 `x64` 双机并行原生构建测试矩阵。

### Fixed / 修复
- Supported macOS binary (`bplist00`) `Info.plist` display name extraction with XML entity unescaping, skipped `env` prefixes and generic wrapper binaries (`sh`, `flatpak`, `python3`) in Linux `.desktop` `Exec=` indexing, and hardened `PROCESS-NAME` rule copying against comma/newline injection. / 支持 macOS 二进制 `bplist00` 格式 `Info.plist` 应用名解析与 XML 实体反转义，修复 Linux `.desktop` `Exec=env` 前缀解析与通用宿主包装器误匹配，并加固 `PROCESS-NAME` 规则快捷复制防逗号/换行注入。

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
