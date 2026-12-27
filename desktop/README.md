# Clash Traffic Stats — Developer Notes (`desktop/`)

完整用户说明与功能介绍见根目录 [README.md](../README.md) / [README_EN.md](../README_EN.md)；发布与打包规范见 [docs/RELEASE.md](../docs/RELEASE.md)。

## 本地开发常用命令

```powershell
# 1. 重新生成品牌图标资产（SVG / PNG / ICO / tray RGBA）
python scripts\generate_brand_assets.py

# 2. 预编译 GPUI DXBC 着色器（仅首次或升级 gpui 后执行）
python scripts\compile_shaders.py

# 3. 静态检查与单元测试
cargo clippy --all-targets -- -D warnings
cargo test

# 4. 热重载 / 打包
.\dev-watch.bat
powershell -ExecutionPolicy Bypass -File scripts\package_windows.ps1
```

## 快捷脚本
- `start-desktop.bat`：启动最新构建（优先 `target\release`，回落 `target\debug` 并复用 `release\traffic.db`）。
- `dev-watch.bat`：监听 `src\*.rs` 变更，自动优雅 `--quit` 退旧实例、增量编译并重开窗口。
- `scripts\dev_reload.ps1`：单次优雅重载（传 `-DebugBuild` 走快速增量 Debug 构建）。
- `scripts\package_windows.ps1`：Release 编译 → 测试 → `--self-test` 冒烟 → 便携 ZIP / NSIS 安装包 → `SHA256SUMS.txt`。

## 数据存储与安全
- 便携模式（存在 `.portable` 或同目录已有 `traffic.db`）：数据与 `settings.json` 存放在程序目录。
- 安装模式：存放在 `%LOCALAPPDATA%\ClashTrafficStats\`。
- 请勿提交 `traffic.db*`、`settings.json`、`dist-artifacts/` 或任何密钥与本机路径。
