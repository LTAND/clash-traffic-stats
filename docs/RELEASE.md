# 发布与打包规范 / Release & Packaging Guide

[中文](#中文) | [English](#english)

---

## 中文

### 1. 语义化版本号（SemVer 2.0.0）
本项目采用 **`MAJOR.MINOR.PATCH`** 版本号（例如 `0.1.0`）：
- **`MAJOR`**：不兼容的数据库结构或重大架构变更。
- **`MINOR`**：向后兼容的新功能（例如新视图、双语、新图表）。
- **`PATCH`**：Bug 修复、性能优化、样式调整或打包微调。

**需保持同步的 3 个版本文件**（统一由 `.\scripts\release.ps1` 管理）：
1. `desktop/Cargo.toml`（`[package] version`）
2. `desktop/packaging/installer.nsi`（`!define APP_VERSION`）
3. `desktop/assets/app.rc`（`FILEVERSION` / `PRODUCTVERSION` / `FileVersion` / `ProductVersion`）

### 2. 本地一键打包（便携版 + NSIS 安装包）
```powershell
# 校验版本号与 CHANGELOG 完整性
.\scripts\release.ps1 -Check

# 编译 Release、跑测试、执行 --self-test 冒烟检测并生成 dist-artifacts/
.\desktop\scripts\package_windows.ps1
```
若本机未安装 NSIS（`makensis.exe`），脚本会自动跳过安装器或可显式传 `-SkipInstaller`，仍会产出绿色便携包与 `SHA256SUMS.txt`。

### 3. 标准发版流程（`dev` → `main`）
```powershell
# 1. 同步版本号并插入 CHANGELOG 模板
.\scripts\release.ps1 -Version 0.2.0

# 2. 编辑 CHANGELOG.md 填写 ## [0.2.0] 中英文更新日志

# 3. 校验一致性（CI 也会执行同一校验）
.\scripts\release.ps1 -Check

# 4. 脱敏检查无个人路径 / 密钥 / *.db 后提交推送至 dev，再快进合并到 main 触发 GitHub Actions 发布
```

### 4. 发布产物命名规范
- `ClashTrafficStats-v<version>-windows-x64-setup.exe`（Windows 双语免提权安装包）
- `ClashTrafficStats-v<version>-windows-x64-portable.zip`（真绿色便携版，内含 `.portable`）
- `SHA256SUMS.txt`（全部资产的 SHA-256 校验值）

### 5. 发版后提交微软 Defender WDSI 开发者白名单（可选，免费）
由于微软 WDSI 需要微软账号交互登录与人机验证，无法在 GitHub Actions 中自动完成；每次 Release 发布后，工作流会在 Summary 中生成待提交清单，按以下 3 步手工提交即可：
1. 打开 https://www.microsoft.com/en-us/wdsi/filesubmission 并登录微软账号；
2. 身份选择 **Software developer**，分别上传 `ClashTrafficStats-v<version>-windows-x64-setup.exe` 与便携包内的 `clash-traffic-stats-desktop.exe`；
3. 选择误报类型（**Incorrectly detected as malware/malicious**），备注本项目为开源本地只读流量统计工具并附上对应 GitHub Release 链接。

---

## English

### 1. Semantic Versioning (SemVer 2.0.0)
This project follows **`MAJOR.MINOR.PATCH`** (e.g. `0.1.0`), managed via `.\scripts\release.ps1` across 3 manifests:
1. `desktop/Cargo.toml` (`[package] version`)
2. `desktop/packaging/installer.nsi` (`!define APP_VERSION`)
3. `desktop/assets/app.rc` (`FILEVERSION` / `PRODUCTVERSION` / `FileVersion` / `ProductVersion`)

### 2. Local Packaging (Portable ZIP + NSIS Installer)
```powershell
.\scripts\release.ps1 -Check
.\desktop\scripts\package_windows.ps1
```
If `makensis.exe` is not installed locally, the script skips NSIS installer creation (or pass `-SkipInstaller`) while still producing the portable ZIP and `SHA256SUMS.txt`.

### 3. Release Workflow (`dev` → `main`)
1. Run `.\scripts\release.ps1 -Version 0.2.0`.
2. Fill in `## [0.2.0]` inside `CHANGELOG.md`.
3. Verify with `.\scripts\release.ps1 -Check`.
4. Run a privacy scan (no personal paths, secrets, or `*.db`), commit on `dev`, merge fast-forward into `main`, and push to trigger `.github/workflows/release.yml`.

### 4. Release Assets
- `ClashTrafficStats-v<version>-windows-x64-setup.exe` — Bilingual per-user NSIS installer.
- `ClashTrafficStats-v<version>-windows-x64-portable.zip` — True portable ZIP (contains `.portable`).
- `SHA256SUMS.txt` — SHA-256 checksums for all published assets.

### 5. Post-Release Microsoft Defender WDSI Submission (Optional, Free)
Microsoft WDSI requires interactive sign-in and verification, so CI prints a checklist in the workflow Summary instead of submitting automatically:
1. Open https://www.microsoft.com/en-us/wdsi/filesubmission and sign in with a Microsoft account.
2. Select **Software developer** and upload `ClashTrafficStats-v<version>-windows-x64-setup.exe` and `clash-traffic-stats-desktop.exe` (from the portable ZIP).
3. Choose **Incorrectly detected as malware/malicious**, note it is an open-source local read-only traffic viewer, and include the GitHub Release URL.
