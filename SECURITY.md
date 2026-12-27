# Security Policy / 安全政策

## Supported Versions / 支持版本

| Version | Supported |
| :--- | :---: |
| `0.1.x` | Yes |
| `< 0.1.0` | No |

## Security Model / 安全模型

- **100% Local Storage**: All traffic statistics (`traffic.db`) and preferences (`settings.json`) are stored locally on the user's machine. Zero telemetry, zero analytics, zero cloud upload.
- **Loopback-Only Collector**: The Clash/Mihomo controller collector strictly enforces loopback endpoints (`127.0.0.1`, `localhost`, `::1`) and refuses non-loopback hosts to prevent leaking controller secrets or polling arbitrary remote endpoints.
- **No Elevated Privileges**: Both the Portable ZIP and NSIS per-user installer operate without administrator elevation (`%LOCALAPPDATA%`).
- **Autostart Validation**: Windows Run-key management validates that the registered executable path matches the current binary before cleanup/update.

---

## Reporting a Vulnerability / 漏洞报告方式

**请勿在公开 Issue 中披露安全漏洞详情。**  
**Please do NOT report security vulnerabilities through public GitHub Issues.**

If you discover a security vulnerability (for example: loopback bypass, path traversal, command injection, unsafe registry manipulation, or accidental credential exposure), please report it privately via **GitHub Security Advisories** ("Security" tab → "Report a vulnerability" in this repository).

Please include / 请尽量提供：

- Affected version and run mode (Portable ZIP / NSIS Setup / source build)
- Minimal reproduction steps or proof of concept (without personal data or real credentials)
- Expected impact and any suggested remediation

We will acknowledge reports as soon as possible and coordinate a fix and disclosure timeline.
