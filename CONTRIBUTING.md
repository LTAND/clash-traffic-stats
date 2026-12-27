# Contributing / 参与贡献

感谢你对 **Clash Traffic Stats** 的关注与贡献！ / Thank you for contributing to **Clash Traffic Stats**!

## 简体中文

### 环境要求

- Windows 10 / 11 (x64)
- Rust stable 工具链（`rustup` 安装，含 `clippy`）
- Python 3（仅用于首次编译 GPUI DXBC 着色器及重新生成品牌图标，无第三方依赖）
- Visual Studio Build Tools（含 C++ 桌面开发与 Windows SDK）
- （可选）NSIS — 仅在需要本地构建 `setup.exe` 安装包时使用

### 本地开发与运行

> **重要**：`desktop/.cargo/config.toml` 使用相对路径 `GPUI_SHADERS_DIR = "target/gpui-shaders"`，因此所有 `cargo` 命令请务必在 `desktop/` 目录下执行。

```powershell
# 1. 拉取依赖源码（首次或升级 gpui 后）
cargo metadata --format-version 1 --manifest-path desktop\Cargo.toml | Out-Null

# 2. 编译 GPUI DXBC 着色器（仅首次或升级 gpui 后需要）
python desktop\scripts\compile_shaders.py

# 3. 进入 desktop/ 运行开发环境
cd desktop
cargo run
```

也可以直接使用 `desktop\scripts\run_dev.ps1` 启动开发调试流程。

### 提交前质量检查

```powershell
cd desktop
cargo clippy --all-targets -- -D warnings
cargo test
cd ..
powershell -ExecutionPolicy Bypass -File scripts\release.ps1 -Check
```

### 规范与安全要求

- **分支约定**：请从 `dev` 拉取特性/修复分支，并向 `dev` 提交 Pull Request。
- **隐私脱敏**：严禁提交 `traffic.db*`、`settings.json`、`desktop/target/`、`dist-artifacts/`、代理订阅链接、密钥、真实个人邮箱、真实访问域名或含本机用户名的硬编码绝对路径。
- **测试要求**：涉及回环地址校验、单实例/进程生命周期、持久化、自启注册表、规则生成等逻辑时，请同时编写正常路径与负面/边界测试。
- **无静默兜底**：避免用空 `catch`、忽略返回值或静默跳过校验掩盖异常状态。
- **Commit 身份**：建议使用 GitHub `noreply` 隐私邮箱提交。

---

## English

### Prerequisites

- Windows 10 / 11 (x64)
- Rust stable toolchain (with `clippy`)
- Python 3 (stdlib only, for compiling GPUI DXBC shaders and regenerating brand assets)
- Visual Studio Build Tools (C++ build tools + Windows SDK)
- *(Optional)* NSIS — only needed when building the `setup.exe` installer locally

### Local Setup

> **Important**: `desktop/.cargo/config.toml` sets `GPUI_SHADERS_DIR = "target/gpui-shaders"` relative to `desktop/`. Always run `cargo` commands from inside `desktop/`.

```powershell
# 1. Fetch crate sources (first time or after gpui upgrades)
cargo metadata --format-version 1 --manifest-path desktop\Cargo.toml | Out-Null

# 2. Precompile GPUI DXBC shaders (first time or after gpui upgrades)
python desktop\scripts\compile_shaders.py

# 3. Run inside desktop/
cd desktop
cargo run
```

You can also use `desktop\scripts\run_dev.ps1` for local development.

### Pre-PR Verification

```powershell
cd desktop
cargo clippy --all-targets -- -D warnings
cargo test
cd ..
powershell -ExecutionPolicy Bypass -File scripts\release.ps1 -Check
```

### Guidelines & Security

- **Branching**: Branch from `dev` and open Pull Requests against `dev`.
- **Privacy**: Never commit `traffic.db*`, `settings.json`, `desktop/target/`, `dist-artifacts/`, proxy subscription URLs, tokens/secrets, personal emails, real browsing domains, or hardcoded local paths.
- **Testing**: Pair happy-path tests with negative/edge-case tests for security boundaries (loopback validation, autostart validation, persistence, single-instance checks).
- **No silent fallbacks**: Do not mask broken states with ignored errors or skipped checks.
- **Git identity**: Prefer your GitHub `noreply` email address.
