<p align="center">
  <img src="assets/brand/logo.svg" width="80" height="80" alt="Clash Traffic Stats Logo" />
</p>

<h1 align="center">Clash Traffic Stats</h1>

<p align="center">
  Lightweight native cross-platform desktop client (Rust + Longbridge <code>gpui-kit</code> + bundled SQLite WAL)<br/>
  Available for <strong>Windows / macOS / Linux</strong> — track daily, weekly, and monthly proxy vs. direct traffic per app and domain.
</p>

<p align="center">
  <a href="https://github.com/LTAND/clash-traffic-stats/blob/main/LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT" /></a>
  <a href="https://github.com/LTAND/clash-traffic-stats/releases/latest"><img src="https://img.shields.io/github/v/release/LTAND/clash-traffic-stats?include_prereleases&amp;label=release" alt="Latest Release" /></a>
  <a href="https://github.com/LTAND/clash-traffic-stats/actions/workflows/ci.yml"><img src="https://img.shields.io/badge/CI-Windows%20%7C%20macOS%20%7C%20Linux-2563EB.svg" alt="CI Platforms" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64%20%7C%20macOS%20arm64%2Fx64%20%7C%20Linux%20x64-059669.svg" alt="Platforms" />
</p>

<p align="center">
  <a href="README.md">简体中文</a> · <strong>English</strong> · <a href="docs/RELEASE.md">Release Guide</a> · <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/hero-dark.png" />
    <source media="(prefers-color-scheme: light)" srcset="assets/screenshots/hero-light.png" />
    <img src="assets/screenshots/hero-light.png" width="100%" alt="Clash Traffic Stats Preview" />
  </picture>
</p>

---

## Key Features

- **Native Performance**: GPU-accelerated UI built with Rust + Longbridge `gpui-kit 1.1.0` (Windows D3D11 / macOS Metal / Linux Vulkan) and bundled `rusqlite` (WAL mode) — **no Python or browser required**.
- **Native Cross-Platform Integration**:
  - **Windows**: Win32 single-instance mutex, Registry silent autostart, WinHTTP update checker, PE version metadata labels.
  - **macOS**: `flock` + Unix Socket single-instance IPC, `LaunchAgent` autostart, `.app` `Info.plist` labels, auto-support for Clash Verge Unix Socket controllers, Dock reopen.
  - **Linux**: `flock` + Unix Socket single-instance IPC, XDG autostart, `.desktop` labels, pure-Rust D-Bus `ksni` tray icon (no GTK main-loop conflict), AppImage `.portable` anchor support.
- **Clear Color Semantics**: **Blue** = Proxy traffic (uses proxy quota), **Green** = Direct traffic (bypass). KPI Card 3 features a live interactive `PieChart` donut paired with color-coded legend dots.
- **Multi-Day Stacked Bar Chart Drill-Down**: Switch preset ranges (**Today / This Week / Last 7 Days / This Month / Last 30 Days / All**); click any daily bar to filter KPI cards, donut chart, and rankings to that single day.
- **Variable-Height Virtualized Table**: `50px` main rows and `32px` expanded domain sub-rows with continuous tree connectors, **Expand All / Collapse All**, sorting, search, filters, and one-click Clash rule copy.
- **Bilingual UI & Themes**: Toggle **`中文 / EN`** (updates both UI and live tray menu/tooltip) and light/dark mode; persists in `settings.json`.
- **Local-Only Privacy & Security**: 100% local SQLite storage with zero telemetry or cloud upload. Strictly enforces loopback endpoints (`127.0.0.1` / `localhost` / `::1` or local `external-controller-unix`) and skips `REJECT` connections.

---

## Screenshots

> Captured with sanitized demo data — no real personal traffic or domains included.

| Light Mode · Expanded App Tree | Dark Mode · Multi-Day Chart Drill-Down |
| :---: | :---: |
| ![Light Mode Preview](assets/screenshots/hero-light.png) | ![Dark Mode Drill-Down Preview](assets/screenshots/hero-dark.png) |

---

## Download

Download the latest binaries from **[GitHub Releases](https://github.com/LTAND/clash-traffic-stats/releases/latest)**:

| Platform | Package | Best For | Default Data Directory |
| :--- | :--- | :--- | :--- |
| Windows x64 | `ClashTrafficStats-vX.Y.Z-windows-x64-setup.exe` | Standard per-user install (bilingual NSIS wizard) | `%LOCALAPPDATA%\ClashTrafficStats\` |
| Windows x64 | `ClashTrafficStats-vX.Y.Z-windows-x64-portable.zip` | True portable ZIP (`.portable` marker) | `./traffic.db` & `./settings.json` beside exe |
| macOS Apple Silicon | `ClashTrafficStats-vX.Y.Z-macos-arm64.dmg` | M1/M2/M3/M4 drag-to-Applications DMG | `~/Library/Application Support/ClashTrafficStats/` |
| macOS Intel | `ClashTrafficStats-vX.Y.Z-macos-x64.dmg` | Intel Mac drag-to-Applications DMG | `~/Library/Application Support/ClashTrafficStats/` |
| Linux x64 | `ClashTrafficStats-vX.Y.Z-linux-x64.deb` | Ubuntu 22.04+ / Debian 12+ / Mint / Deepin | `~/.local/share/ClashTrafficStats/` |
| Linux x64 | `ClashTrafficStats-vX.Y.Z-linux-x64-portable.tar.gz` | All distros portable tarball (`.portable` marker) | `./traffic.db` & `./settings.json` in folder |

> [!NOTE]
> **Unsigned Open-Source Builds**
> - **Windows SmartScreen**: Verify `SHA256SUMS.txt` and click **More info → Run anyway**.
> - **macOS Gatekeeper**: Ad-hoc signed builds are not notarized by Apple. Drag the app into `/Applications` and run once:
>   ```bash
>   xattr -cr "/Applications/Clash Traffic Stats.app"
>   ```

---

## Quick Start

### 1. Connect to Clash Verge External Controller
Open **Clash Verge → Settings → External Controller** and enable it (default `127.0.0.1:9097`; on macOS/Linux, `external-controller-unix` is also auto-detected). The collector polls every 2 seconds with zero manual secret setup.

### 2. Tray Behavior & CLI Flags
- Closing the window hides it to the system tray (on macOS, clicking the Dock icon reopens it). Right-click the tray icon → **Quit** to exit completely.
- CLI flags: `--minimized`, `--db <path>`, `--self-test`, `--quit`. Environment variables: `CLASH_STATS_DB`, `CLASH_VERGE_DIR`.

---

## Build & Package

### Common
```bash
python3 desktop/scripts/generate_brand_assets.py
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
bash desktop/scripts/package_macos.sh --target aarch64-apple-darwin
# Or Intel:
bash desktop/scripts/package_macos.sh --target x86_64-apple-darwin
```

### Linux (Ubuntu 22.04+)
```bash
sudo apt-get install -y --no-install-recommends \
  pkg-config libx11-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libvulkan-dev libdbus-1-dev

bash desktop/scripts/package_linux.sh
```

---

## License & Contributing

- **License**: Released under the [MIT License](LICENSE).
- **Contributing**: See [CONTRIBUTING.md](CONTRIBUTING.md).
- **Security**: Follow [SECURITY.md](SECURITY.md) for private vulnerability reports.
