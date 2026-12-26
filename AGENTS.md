# AGENTS.md

本仓库的所有协作与 AI Agent 操作必须严格遵守以下安全规范。

## 禁止上传敏感信息

1. **严禁暂存、提交或推送任何运行时个人数据与状态文件**（已列入 `.gitignore`，禁止使用 `git add -f` 强行添加）：
   - `traffic.db`、`traffic.db-shm`、`traffic.db-wal`
   - `stats-data.js`、`stats-data.js.tmp`
   - `collector.lock`、`collector.pid`、`collector.stop`
   - `__pycache__/`、`*.pyc`
2. **严禁在代码、脚本、文档、注释或 commit message 中写入敏感信息**：
   - 真实的 API Key、Token、密钥、密码、Cookie
   - 代理订阅链接、节点地址与凭据
   - 个人真实邮箱（提交身份请使用 GitHub noreply 隐私邮箱）
   - 个人真实的域名访问记录、流量日志或截图
   - 包含本机用户名或特定软件安装目录的硬编码绝对路径（一律改用相对路径、环境变量或 `PATH` 解析）
3. **每次 `git commit` 与 `git push` 前必须执行检查**：
   - 执行 `git diff --cached --name-only`，确认暂存区只包含预期的源码或文档文件。
   - 对暂存区执行敏感信息正则扫描（检查用户名路径、硬盘安装路径、密钥/Token 前缀、订阅 URL、真实邮箱等）。
   - 一旦发现疑似敏感信息，**立即中止提交与推送**，完成脱敏或加入 `.gitignore` 并重新确认后才可继续；无法确认是否安全时必须先征询用户意见。
