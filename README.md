# clash-traffic-stats

极简本地 Clash Verge Rev (Mihomo) 按应用与域名流量统计工具：**零第三方依赖、零监听端口、数据仅保存在本地**。

## 核心特性

- **极简与高性能**：纯 Python 3.10 标准库静默采集（`pythonw.exe` 无黑框），不安装任何 `pip`/`npm` 依赖；单文件纯原生 HTML 看板，直接双击 `file://` 秒开。
- **日 / 周 / 月持久化统计**：每 15 秒批量写入本地 SQLite（WAL 模式），支持 **今日 / 本周 / 近 7 天 / 本月 / 近 30 天 / 全部** 时间范围与每日代理/直连堆叠趋势图。
- **应用中文名自动识别**：内置 80+ 常见应用中文名映射；未收录程序自动通过 Windows `version.dll` 读取 `.exe` 的 PE 描述信息（`FileDescription` / `ProductName`）并缓存至本地 `app_meta` 表，主行显示中文名、副行保留进程名。
- **域名与 IP 明细追踪**：按「日期 + 进程名 + 域名/目标 IP」统计代理与直连字节数（自动过滤 `REJECT` 广告拦截流量），导出时每个应用每天保留近 90 天 Top 30 域名/IP。
- **双视图与检索**：支持 **按应用 / 按域名** 切换；在应用视图点击任意行可展开该应用的域名/IP 明细；搜索框同时匹配中文名、进程名和域名；支持按代理/直连筛选与排序。
- **安全设计**：自身不监听任何端口、不联网；仅允许连接本机回环地址（`127.0.0.1` / `localhost` / `::1`）；自动读取 Clash Verge Rev 配置中的端口与密钥并使用 Bearer 鉴权；遇到临时数据库锁时自动重试。

## 环境要求

- **操作系统**：Windows 10 / 11（使用了 `msvcrt` 文件锁、`.bat` 启动脚本及 Windows `version.dll`）。
- **Python**：Python 3.10 及以上，且 `python`、`pythonw` 已加入系统 `PATH`。
- **Clash 客户端**：Clash Verge Rev（Mihomo 内核），需开启 **外部控制**（仅本机回环地址），且使用 TUN 模式或系统代理以返回进程名。

## 快速开始

1. 克隆仓库并进入目录：

   ```powershell
   git clone https://github.com/LTAND/clash-traffic-stats.git
   cd clash-traffic-stats
   ```

2. 在 Clash Verge Rev 中打开 **设置 → 外部控制**，开启本机监听（默认 `127.0.0.1:9097`，建议设置一个随机密钥并保存）。
3. （可选）运行内置自测：

   ```powershell
   python collector.pyw --self-test
   ```

4. 双击 **`start-and-open.bat`**，静默启动后台采集器并打开 **`dashboard.html`** 统计看板。

## 常用命令

```powershell
python collector.pyw --status          # 查看采集器运行状态、PID 与记录行数
python collector.pyw --stop            # 安全停止采集器并落盘数据
python collector.pyw --toggle-startup  # 开启或取消开机自启（启动文件夹快捷方式）
python collector.pyw --self-test       # 运行本地模拟接口自测
```

## 文件说明

| 文件 | 说明 |
| :--- | :--- |
| `collector.pyw` | 后台静默采集器（SQLite WAL 聚合 + PE 描述读取 + `stats-data.js` 原子导出） |
| `dashboard.html` | 单文件静态可视化看板（明暗自适应、双视图、可展开域名明细、15 秒自动刷新） |
| `start-and-open.bat` | 一键启动采集器并打开看板 |
| `stop-collector.bat` | 安全停止采集器 |
| `toggle-autostart.bat` | 开关 Windows 启动文件夹开机自启 |
| `clash-verge-script.js` | Clash Verge Rev 全局扩展脚本模板（含隐私埋点拦截与国内常用软件直连规则，已脱敏） |
| `.gitignore` | 排除数据库、导出数据、锁/PID 等个人运行文件 |
| `AGENTS.md` | 仓库级 AI Agent 安全协作规范（严禁提交敏感信息） |

## 附：国内软件直连全局扩展脚本

仓库附带一份已脱敏的 Clash Verge Rev 2.x 全局扩展脚本模板 [`clash-verge-script.js`](./clash-verge-script.js)，内置常见国内聊天/办公、网盘/下载、远程控制、影音、游戏平台进程直连规则、`GEOSITE,category-ads-all,REJECT` 全局去广告与埋点拦截，并会自动在原订阅 `GEOIP,CN` 前无侵入插入本地 `geosite.dat` 国内域名规则（`private`、`apple-cn`、`microsoft@cn`、`category-games@cn`、`cn`），自动去重且不覆盖订阅原有海外策略组。

**使用方法**：打开 Clash Verge Rev → 左侧 **订阅** → 右键 **全局扩展脚本** → **编辑文件** → 将 `clash-verge-script.js` 内容粘贴保存后，重新加载一次当前订阅即可生效。

## 安全与隐私规范

- 所有应用与域名流量统计均仅保存在本地 `traffic.db` 与 `stats-data.js`，不上传任何云端。
- **严禁将以下内容提交或推送到 Git 仓库**：
  - 本地运行数据与状态文件（`traffic.db`、`traffic.db-shm`、`traffic.db-wal`、`stats-data.js`、`stats-data.js.tmp`、`collector.lock`、`collector.pid`、`collector.stop`）
  - 真实 API 密钥、Token、密码、代理订阅链接或节点配置
  - 个人真实邮箱、个人访问记录或含本机用户名/安装目录的绝对路径
- 协作与 AI Agent 请严格遵守 [AGENTS.md](./AGENTS.md) 中的脱敏与提交前扫描规则。
