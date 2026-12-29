# 发布与打包规范 / Release & Packaging Guide

[中文](#中文) | [English](#english)

---

## 中文

### 1. 语义化版本号（SemVer 2.0.0）
本项目采用 **`MAJOR.MINOR.PATCH`** 版本号（例如 `0.5.0`）：
- **`MAJOR`**：不兼容的数据库结构或重大架构变更。
- **`MINOR`**：向后兼容的新功能（例如新视图、双语、新图表、新平台）。
- **`PATCH`**：Bug 修复、性能优化、样式调整或打包微调。

**需保持同步的 4 个版本文件**（统一由 `scripts/release.ps1` 管理，支持 Windows PowerShell 与跨平台 `pwsh`）：
1. `desktop/Cargo.toml`（`[package] version`）
2. `desktop/packaging/installer.nsi`（`!define APP_VERSION`）
3. `desktop/assets/app.rc`（`FILEVERSION` / `PRODUCTVERSION` / `FileVersion` / `ProductVersion`）
4. `desktop/packaging/macos/Info.plist`（`CFBundleShortVersionString` / `CFBundleVersion`）

### 2. 各平台本地打包
```powershell
# 校验版本号与 CHANGELOG 完整性
pwsh -File scripts/release.ps1 -Check

# Windows
.\desktop\scripts\package_windows.ps1
```
```bash
# macOS (Apple Silicon / Intel)
bash desktop/scripts/package_macos.sh --target aarch64-apple-darwin
bash desktop/scripts/package_macos.sh --target x86_64-apple-darwin

# Linux (Ubuntu 22.04+ / Debian 12+)
bash desktop/scripts/package_linux.sh
```

### 3. 标准发版流程（`dev` → `main`）
1. 在 `dev` 分支执行 `pwsh -File scripts/release.ps1 -Version X.Y.Z`。
2. 在 `CHANGELOG.md` 填写 `## [X.Y.Z]` 中英文更新日志。
3. 执行 `pwsh -File scripts/release.ps1 -Check` 校验一致性。
4. 确认 CI（`check-windows` / `check-macos` / `check-linux`）全绿且无敏感信息后，快进合并到 `main` 推送以触发三平台 Release 流水线。

### 4. 发布产物命名规范
- `ClashTrafficStats-v<version>-windows-x64-setup.exe`
- `ClashTrafficStats-v<version>-windows-x64-portable.zip`
- `ClashTrafficStats-v<version>-macos-arm64.dmg`
- `ClashTrafficStats-v<version>-macos-x64.dmg`
- `ClashTrafficStats-v<version>-linux-x64.deb`
- `ClashTrafficStats-v<version>-linux-x64-portable.tar.gz`
- `SHA256SUMS.txt`（全部 6 个资产的统一 SHA-256 校验值）

---

## English

### 1. Semantic Versioning (SemVer 2.0.0)
Managed across 4 manifests via `scripts/release.ps1` (compatible with both Windows PowerShell and cross-platform `pwsh`):
1. `desktop/Cargo.toml` (`[package] version`)
2. `desktop/packaging/installer.nsi` (`!define APP_VERSION`)
3. `desktop/assets/app.rc` (`FILEVERSION` / `PRODUCTVERSION` / `FileVersion` / `ProductVersion`)
4. `desktop/packaging/macos/Info.plist` (`CFBundleShortVersionString` / `CFBundleVersion`)

### 2. Local Packaging
- **Windows**: `.\desktop\scripts\package_windows.ps1`
- **macOS**: `bash desktop/scripts/package_macos.sh --target aarch64-apple-darwin` (or `x86_64-apple-darwin`)
- **Linux**: `bash desktop/scripts/package_linux.sh`

### 3. Release Workflow (`dev` → `main`)
1. Run `pwsh -File scripts/release.ps1 -Version X.Y.Z` on `dev`.
2. Fill in `## [X.Y.Z]` inside `CHANGELOG.md`.
3. Verify with `pwsh -File scripts/release.ps1 -Check`.
4. After `check-windows`, `check-macos`, and `check-linux` pass and privacy checks succeed, fast-forward merge `dev` into `main` and push to trigger `.github/workflows/release.yml`.

### 4. Release Assets
- `ClashTrafficStats-v<version>-windows-x64-setup.exe`
- `ClashTrafficStats-v<version>-windows-x64-portable.zip`
- `ClashTrafficStats-v<version>-macos-arm64.dmg`
- `ClashTrafficStats-v<version>-macos-x64.dmg`
- `ClashTrafficStats-v<version>-linux-x64.deb`
- `ClashTrafficStats-v<version>-linux-x64-portable.tar.gz`
- `SHA256SUMS.txt`
