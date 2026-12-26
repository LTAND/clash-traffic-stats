# clash-traffic-stats

极简本地 Clash Verge (Mihomo) 按应用流量统计：零第三方依赖、不监听端口、不记录域名/IP。

- `collector.pyw`：采集器，轮询本机 `/connections`，按「日期 + 进程名」累计代理/直连字节数到本地 SQLite。
- `dashboard.html`：静态看板，双击打开，支持 今日/本周/近7天/本月/近30天/全部。
- `*.bat`：启动 / 停止 / 开机自启开关（需 `python`、`pythonw` 在 PATH 中）。

## 使用
1. Clash Verge → 设置 → 开启外部控制（仅本机回环地址）。
2. 运行 `start-and-open.bat`。
3. 自测：`python collector.pyw --self-test`。

采集器自动读取 Clash Verge 配置中的端口与密钥；仅允许连接回环地址。
`traffic.db`、`stats-data.js` 为个人运行数据，已被 `.gitignore` 排除。
