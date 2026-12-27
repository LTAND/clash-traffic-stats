## Summary / 变更说明

<!-- Briefly describe what this PR changes and why. / 简要说明本次改动内容与目的 -->

## Type of Change / 变更类型

- [ ] Bug fix / 问题修复
- [ ] Feature / 新功能
- [ ] Refactor / 重构优化
- [ ] Docs / CI / 工程配置

## Checklist / 提交前检查

- [ ] `cargo clippy --all-targets -- -D warnings` (run inside `desktop/`) passes with 0 warnings
- [ ] `cargo test` (run inside `desktop/`) passes
- [ ] `powershell -ExecutionPolicy Bypass -File scripts/release.ps1 -Check` passes (if version/packaging touched)
- [ ] Security, loopback, persistence, or state changes include paired positive & negative tests / 安全或状态变更已配对正负面测试
- [ ] No `traffic.db*`, `settings.json`, secrets, subscription URLs, personal domains, real emails, or hardcoded local paths are included / 未包含任何个人数据、敏感信息或硬编码本机路径
