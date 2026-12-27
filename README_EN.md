<p align="center">
  <img src="assets/brand/logo.svg" width="80" height="80" alt="Clash Traffic Stats Logo" />
</p>

<h1 align="center">Clash Traffic Stats</h1>

<p align="center">
  Lightweight native Windows desktop client (Rust + Longbridge <code>gpui-kit</code> + bundled SQLite WAL)<br/>
  Track daily, weekly, and monthly proxy vs. direct traffic per app and domain, with one-click Clash rule copy.
</p>

<p align="center">
  <a href="https://github.com/LTAND/clash-traffic-stats/blob/main/LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT" /></a>
  <a href="https://github.com/LTAND/clash-traffic-stats/releases/latest"><img src="https://img.shields.io/github/v/release/LTAND/clash-traffic-stats?include_prereleases&amp;label=release" alt="Latest Release" /></a>
  <a href="https://github.com/LTAND/clash-traffic-stats/actions/workflows/ci.yml"><img src="https://github.com/LTAND/clash-traffic-stats/actions/workflows/ci.yml/badge.svg" alt="CI Status" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-0078D4.svg" alt="Platform: Windows x64" />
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

- **Native Performance**: GPU-accelerated UI built with Rust + Longbridge `gpui-kit 1.1.0` and bundled `rusqlite` (WAL mode) — **no Python or browser required**.
- **Clear Color Semantics**: **Blue** = Proxy traffic (uses proxy quota), **Green** = Direct traffic (bypass). KPI Card 3 features a live interactive `PieChart` donut paired with color-coded legend dots.
- **Multi-Day Stacked Bar Chart Drill-Down**: Switch preset ranges (**Today / This Week / Last 7 Days / This Month / Last 30 Days / All**); click any daily bar to filter KPI cards, the donut chart, and app/domain rankings to that single day, with a one-click reset pill and table action to return to the active range.
- **Variable-Height Virtualized Table**: Comfortable `50px` main rows and compact `32px` expanded domain sub-rows with continuous tree connectors, **Expand All / Collapse All**, column sorting, search, and traffic filters.
- **One-Click Clash Rules**: Copy standard `PROCESS-NAME`, `DOMAIN`, or `IP-CIDR` `DIRECT` / `REJECT` rules straight to your clipboard.
- **Bilingual UI & Themes**: Toggle **`中文 / EN`** (updates both UI and live Windows tray menu/tooltip) and light/dark mode from the title bar; language preference persists in `settings.json`.
- **Built-in Usage Guide**: Open the **Guide** side sheet for quick-start steps, color legend, detected API controller, storage mode badge, and one-click DB path copy.
- **Local-Only Privacy & Security**: 100% local SQLite storage with zero telemetry or cloud upload. The collector strictly enforces loopback endpoints (`127.0.0.1` / `localhost` / `::1`) and skips `REJECT` connections.

---

## Screenshots

> Captured with sanitized demo data — no real personal traffic or domains included.

| Light Mode · Expanded App Tree | Dark Mode · Multi-Day Chart Drill-Down |
| :---: | :---: |
| ![Light Mode Preview](assets/screenshots/hero-light.png) | ![Dark Mode Drill-Down Preview](assets/screenshots/hero-dark.png) |

---

## Download

Download the latest binaries from **[GitHub Releases](https://github.com/LTAND/clash-traffic-stats/releases/latest)**:

| Package | Best For | Data Directory |
| :--- | :--- | :--- |
| `ClashTrafficStats-vX.Y.Z-windows-x64-setup.exe` | Standard per-user install (no admin required, bilingual NSIS wizard) | `%LOCALAPPDATA%\ClashTrafficStats\` (preserved on upgrade/uninstall) |
| `ClashTrafficStats-vX.Y.Z-windows-x64-portable.zip` | True portable mode (includes `.portable` marker, extract & run) | `./traffic.db` and `./settings.json` beside the executable |

> [!NOTE]
> **Windows SmartScreen & SHA-256 Verification**  
> Release binaries are currently unsigned (no commercial code-signing certificate), so Windows Defender SmartScreen may display *"Windows protected your PC"* on first launch. After downloading from the official Releases page and verifying the checksum against `SHA256SUMS.txt`, click **More info → Run anyway** (or build from source below).
>
> ```powershell
> Get-FileHash .\ClashTrafficStats-vX.Y.Z-windows-x64-portable.zip -Algorithm SHA256
> # Compare with SHA256SUMS.txt on the GitHub Release page
> ```

---

## Quick Start

### 1. Enable Clash Verge External Controller
Open **Clash Verge → Settings → External Controller**, make sure it is enabled and saved (default `127.0.0.1:9097`). The client automatically reads the endpoint and secret and polls every 2 seconds.

### 2. Storage Modes
- **Portable Mode (Portable ZIP)**: Contains a `.portable` marker file; stores `traffic.db` and `settings.json` beside the executable.
- **Installed Mode (NSIS Setup)**: Per-user install under `%LOCALAPPDATA%\Programs\ClashTrafficStats`; stores data in `%LOCALAPPDATA%\ClashTrafficStats\` and preserves history across upgrades and uninstalls.

### 3. CLI Flags
- `--minimized` — Start silently in the system tray.
- `--db <path>` (or `CLASH_STATS_DB` env var) — Override database file path.
- `--self-test` — Run end-to-end self-test and exit.
- `--quit` — Gracefully shut down any running instance.

---

## Build & Package

```powershell
# 1. Regenerate unified brand assets (Python stdlib only)
python desktop\scripts\generate_brand_assets.py

# 2. Precompile GPUI DXBC shaders (first time or after gpui upgrades)
python desktop\scripts\compile_shaders.py

# 3. Run unit tests
cargo test --manifest-path desktop\Cargo.toml

# 4. Validate version consistency & CHANGELOG
.\scripts\release.ps1 -Check

# 5. Build, test, smoke-check, and package Windows artifacts + SHA256SUMS.txt
.\desktop\scripts\package_windows.ps1
```

---

## Repository Layout

```text
assets/brand/             # Unified brand logo (SVG / 256px PNG)
assets/screenshots/       # Sanitized light/dark UI screenshots (README)
desktop/                  # Rust + gpui-kit native Windows desktop client
  assets/                 # Embedded assets (logo.svg / icon.ico / tray-32.rgba / app.rc)
  packaging/installer.nsi # Bilingual per-user NSIS installer script
  scripts/                # Asset generator, shader compiler, hot reload, and packager
  src/                    # Collector, SQLite, i18n, settings, and UI modules
scripts/release.ps1       # Version sync and validation script
.github/
  ISSUE_TEMPLATE/         # Bilingual Bug / Feature issue forms
  PULL_REQUEST_TEMPLATE.md
  workflows/              # CI gate (ci.yml) and release workflow (release.yml)
docs/RELEASE.md           # Bilingual release & packaging guide
LICENSE                   # MIT License
CONTRIBUTING.md           # Contributor guide
SECURITY.md               # Security policy & vulnerability reporting
```

---

## License & Contributing

- **License**: Released under the [MIT License](LICENSE).
- **Contributing**: Issues and Pull Requests are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a PR.
- **Security**: Please do not disclose vulnerabilities in public Issues — follow [SECURITY.md](SECURITY.md) to report privately via GitHub Security Advisories.
