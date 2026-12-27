<p align="center">
  <img src="assets/brand/logo.svg" width="80" height="80" alt="Clash Traffic Stats Logo" />
</p>

<h1 align="center">Clash Traffic Stats</h1>

<p align="center">
  Lightweight native Windows desktop client (Rust + Longbridge <code>gpui-kit</code> + bundled SQLite WAL)<br/>
  Track daily, weekly, and monthly proxy vs. direct traffic per app and domain, with one-click Clash rule copy.
</p>

<p align="center">
  <a href="README.md">简体中文</a> · <strong>English</strong> · <a href="docs/RELEASE.md">Release Guide</a> · <a href="CHANGELOG.md">Changelog</a>
</p>

---

## Key Features

- **Native Performance**: GPU-accelerated UI built with Rust + Longbridge `gpui-kit 1.1.0` and bundled `rusqlite` (WAL mode) — **no Python or browser required**.
- **Clear Color Semantics**: **Blue** = Proxy traffic (uses proxy quota), **Green** = Direct traffic (bypass). KPI Card 3 features a live interactive `PieChart` donut paired with color-coded legend dots.
- **Variable-Height Virtualized Table**: Comfortable `50px` main rows and compact `32px` expanded domain sub-rows with continuous tree connectors, **Expand All / Collapse All**, column sorting, search, and traffic filters.
- **One-Click Clash Rules**: Copy standard `PROCESS-NAME`, `DOMAIN`, or `IP-CIDR` `DIRECT` / `REJECT` rules straight to your clipboard.
- **Bilingual UI & Themes**: Toggle **`中文 / EN`** (updates both UI and live Windows tray menu/tooltip) and light/dark mode from the title bar; language preference persists in `settings.json`.
- **Built-in Usage Guide**: Open the **Guide** side sheet for quick-start steps, color legend, detected API controller, storage mode badge, and one-click DB path copy.
- **Local-Only Privacy & Security**: 100% local SQLite storage with zero telemetry or cloud upload. The collector strictly enforces loopback endpoints (`127.0.0.1` / `localhost` / `::1`) and skips `REJECT` connections.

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
desktop/                  # Rust + gpui-kit native Windows desktop client
  assets/                 # Embedded assets (logo.svg / icon.ico / tray-32.rgba / app.rc)
  packaging/installer.nsi # Bilingual per-user NSIS installer script
  scripts/                # Asset generator, shader compiler, hot reload, and packager
  src/                    # Collector, SQLite, i18n, settings, and UI modules
scripts/release.ps1       # Version sync and validation script
.github/workflows/        # GitHub Actions release workflow
docs/RELEASE.md           # Bilingual release & packaging guide
```
