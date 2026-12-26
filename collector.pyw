# -*- coding: utf-8 -*-
"""Zero-dependency, zero-open-port local Clash (Mihomo) per-app traffic collector."""

import datetime
import http.client
import json
import msvcrt
import os
import re
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

APP_DIR = os.path.dirname(os.path.abspath(__file__))
DB_PATH = os.path.join(APP_DIR, "traffic.db")
STATS_JS_PATH = os.path.join(APP_DIR, "stats-data.js")
LOCK_PATH = os.path.join(APP_DIR, "collector.lock")
PID_PATH = os.path.join(APP_DIR, "collector.pid")
STOP_PATH = os.path.join(APP_DIR, "collector.stop")

CLASH_VERGE_DIR = os.path.join(
    os.environ.get("APPDATA", ""),
    "io.github.clash-verge-rev.clash-verge-rev",
)
_PY_DIR = os.path.dirname(sys.executable)
PYTHONW_EXE = os.path.join(_PY_DIR, "pythonw.exe")
STARTUP_LNK_NAME = "ClashTrafficStats.lnk"

LOOPBACK_HOSTS = {"127.0.0.1", "localhost", "::1"}
POLL_INTERVAL = 2.0
RETRY_INTERVAL = 5.0
FLUSH_INTERVAL = 15.0
KEEP_DAYS = 370


def _parse_yaml_scalar(raw: str) -> str:
    val = raw.strip()
    if not val:
        return ""
    if (val[0] == "'" and val[-1] == "'") or (val[0] == '"' and val[-1] == '"'):
        return val[1:-1].strip()
    # Strip trailing inline YAML comment for unquoted values
    val = re.split(r"\s+#", val, maxsplit=1)[0].strip()
    return val


def _extract_top_level_fields(yaml_path: str) -> tuple[str, str]:
    controller = ""
    secret = ""
    try:
        with open(yaml_path, "r", encoding="utf-8") as f:
            for line in f:
                m_ctrl = re.match(r"^external-controller\s*:\s*(.*)$", line)
                if m_ctrl:
                    controller = _parse_yaml_scalar(m_ctrl.group(1))
                    continue
                m_sec = re.match(r"^secret\s*:\s*(.*)$", line)
                if m_sec:
                    secret = _parse_yaml_scalar(m_sec.group(1))
    except OSError:
        pass
    return controller, secret


def _split_host_port(controller: str) -> tuple[str, int] | None:
    if not controller:
        return None
    s = controller.strip()
    if s.startswith("["):
        m = re.match(r"^\[([^\]]+)\]:(\d+)$", s)
        if not m:
            return None
        host, port = m.group(1), int(m.group(2))
    elif s.startswith(":"):
        host, port = "127.0.0.1", int(s[1:])
    elif ":" in s:
        host, port_str = s.rsplit(":", 1)
        if not port_str.isdigit():
            return None
        host, port = host.strip(), int(port_str)
    else:
        return None
    if port <= 0 or port > 65535:
        return None
    return host, port


def read_clash_api_config(verge_dir: str = CLASH_VERGE_DIR) -> tuple[str, int, str, bool]:
    """Return (host, port, secret, allowed_loopback)."""
    ctrl_v, sec_v = _extract_top_level_fields(os.path.join(verge_dir, "clash-verge.yaml"))
    ctrl_c, sec_c = _extract_top_level_fields(os.path.join(verge_dir, "config.yaml"))

    controller = ctrl_v or ctrl_c or "127.0.0.1:9097"
    secret = sec_v if ctrl_v else (sec_c or sec_v)

    parsed = _split_host_port(controller)
    if not parsed:
        return "127.0.0.1", 9097, secret, True
    host, port = parsed
    allowed = host.lower() in LOOPBACK_HOSTS
    return host, port, secret, allowed


def init_db(db_path: str) -> sqlite3.Connection:
    conn = sqlite3.connect(db_path, timeout=10.0)
    conn.execute("PRAGMA journal_mode=WAL;")
    conn.execute("PRAGMA synchronous=NORMAL;")
    conn.execute(
        """
        CREATE TABLE IF NOT EXISTS daily_app_traffic (
            day TEXT NOT NULL,
            app TEXT NOT NULL,
            proxy_up INTEGER NOT NULL DEFAULT 0,
            proxy_down INTEGER NOT NULL DEFAULT 0,
            direct_up INTEGER NOT NULL DEFAULT 0,
            direct_down INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (day, app)
        ) WITHOUT ROWID;
        """
    )
    conn.commit()
    return conn


def flush_pending(db: sqlite3.Connection, pending: dict[tuple[str, str], list[int]]) -> None:
    if not pending:
        return
    rows = [
        (day, app, vals[0], vals[1], vals[2], vals[3])
        for (day, app), vals in pending.items()
        if vals[0] or vals[1] or vals[2] or vals[3]
    ]
    if rows:
        db.executemany(
            """
            INSERT INTO daily_app_traffic (day, app, proxy_up, proxy_down, direct_up, direct_down)
            VALUES (?, ?, ?, ?, ?, ?)
            ON CONFLICT(day, app) DO UPDATE SET
                proxy_up = proxy_up + excluded.proxy_up,
                proxy_down = proxy_down + excluded.proxy_down,
                direct_up = direct_up + excluded.direct_up,
                direct_down = direct_down + excluded.direct_down;
            """,
            rows,
        )
        db.commit()
    pending.clear()


def export_stats_js(
    db: sqlite3.Connection,
    out_path: str,
    status: str,
    controller: str,
    status_detail: str = "",
) -> None:
    cutoff = (datetime.date.today() - datetime.timedelta(days=KEEP_DAYS)).isoformat()
    rows = db.execute(
        """
        SELECT day, app, proxy_up, proxy_down, direct_up, direct_down
        FROM daily_app_traffic
        WHERE day >= ?
        ORDER BY day ASC, app ASC;
        """,
        (cutoff,),
    ).fetchall()

    payload = {
        "generatedAt": datetime.datetime.now().strftime("%Y-%m-%d %H:%M:%S"),
        "status": status,
        "controller": controller,
        "statusDetail": status_detail,
        "rows": rows,
    }
    js = "window.CLASH_TRAFFIC_DATA = " + json.dumps(
        payload, ensure_ascii=False, separators=(",", ":")
    ) + ";\n"

    tmp_path = out_path + ".tmp"
    with open(tmp_path, "w", encoding="utf-8", newline="\n") as f:
        f.write(js)
        f.flush()
    os.replace(tmp_path, out_path)


def extract_app_name(meta: dict) -> str:
    proc = (meta.get("process") or "").strip()
    if proc:
        return proc
    proc_path = (meta.get("processPath") or "").strip()
    if proc_path:
        base = os.path.basename(proc_path.replace("/", "\\"))
        if base:
            return base
    return "System / Unknown"


def classify_chain(chains: list) -> str:
    if not chains:
        return "direct"
    leaf = str(chains[0]).strip().upper()
    if leaf.startswith("REJECT"):
        return "reject"
    if leaf in ("DIRECT", "COMPATIBLE", "PASS"):
        return "direct"
    return "proxy"


class TrafficTracker:
    """Computes incremental per-app traffic deltas without double-counting."""

    def __init__(self) -> None:
        self.seeded = False
        self.seen_conns: dict[str, tuple[int, int]] = {}
        self.pending: dict[tuple[str, str], list[int]] = {}

    def reset_stream(self) -> None:
        self.seeded = False
        self.seen_conns.clear()

    def process_snapshot(self, payload: dict, day: str | None = None) -> None:
        today = day or datetime.date.today().isoformat()
        conns = payload.get("connections") or []
        next_seen: dict[str, tuple[int, int]] = {}

        if not self.seeded:
            for conn in conns:
                cid = conn.get("id")
                if not cid:
                    continue
                up = int(conn.get("upload") or 0)
                down = int(conn.get("download") or 0)
                next_seen[cid] = (up, down)
            self.seen_conns = next_seen
            self.seeded = True
            return

        for conn in conns:
            cid = conn.get("id")
            if not cid:
                continue
            up = int(conn.get("upload") or 0)
            down = int(conn.get("download") or 0)
            prev = self.seen_conns.get(cid)
            if prev is None:
                du, dd = up, down
            else:
                du = up - prev[0] if up >= prev[0] else 0
                dd = down - prev[1] if down >= prev[1] else 0
            next_seen[cid] = (up, down)

            if du <= 0 and dd <= 0:
                continue

            kind = classify_chain(conn.get("chains") or [])
            if kind == "reject":
                continue

            app = extract_app_name(conn.get("metadata") or {})
            key = (today, app)
            bucket = self.pending.get(key)
            if bucket is None:
                bucket = [0, 0, 0, 0]
                self.pending[key] = bucket
            if kind == "direct":
                bucket[2] += du
                bucket[3] += dd
            else:
                bucket[0] += du
                bucket[1] += dd

        self.seen_conns = next_seen


def fetch_connections(
    http_conn: http.client.HTTPConnection | None,
    host: str,
    port: int,
    secret: str,
) -> tuple[http.client.HTTPConnection, dict]:
    if http_conn is None or http_conn.host != host or http_conn.port != port:
        if http_conn is not None:
            try:
                http_conn.close()
            except Exception:
                pass
        http_conn = http.client.HTTPConnection(host, port, timeout=3.0)

    headers = {"Connection": "keep-alive"}
    if secret:
        headers["Authorization"] = f"Bearer {secret}"

    http_conn.request("GET", "/connections", headers=headers)
    resp = http_conn.getresponse()
    body = resp.read()
    if resp.status != 200:
        raise RuntimeError(f"HTTP {resp.status}")
    return http_conn, json.loads(body.decode("utf-8"))


def acquire_lock(lock_path: str):
    fh = open(lock_path, "a+b")
    fh.seek(0, os.SEEK_END)
    if fh.tell() == 0:
        fh.write(b"0")
        fh.flush()
    fh.seek(0)
    try:
        msvcrt.locking(fh.fileno(), msvcrt.LK_NBLCK, 1)
    except OSError:
        fh.close()
        return None
    return fh


def is_lock_held(lock_path: str) -> bool:
    if not os.path.exists(lock_path):
        return False
    fh = acquire_lock(lock_path)
    if fh is None:
        return True
    try:
        fh.seek(0)
        msvcrt.locking(fh.fileno(), msvcrt.LK_UNLCK, 1)
    finally:
        fh.close()
    return False


def read_pid(pid_path: str) -> int | None:
    try:
        with open(pid_path, "r", encoding="utf-8") as f:
            txt = f.read().strip()
            return int(txt) if txt.isdigit() else None
    except OSError:
        return None


def read_stats_meta(stats_js_path: str) -> dict | None:
    try:
        with open(stats_js_path, "r", encoding="utf-8") as f:
            txt = f.read().strip()
        prefix = "window.CLASH_TRAFFIC_DATA = "
        if txt.startswith(prefix):
            txt = txt[len(prefix):]
        if txt.endswith(";"):
            txt = txt[:-1]
        data = json.loads(txt)
        return {
            "generatedAt": data.get("generatedAt"),
            "status": data.get("status"),
            "controller": data.get("controller"),
            "statusDetail": data.get("statusDetail"),
            "rowCount": len(data.get("rows") or []),
        }
    except Exception:
        return None


def cmd_status() -> int:
    running = is_lock_held(LOCK_PATH)
    pid = read_pid(PID_PATH) if running else None
    meta = read_stats_meta(STATS_JS_PATH)
    print(f"运行状态: {'运行中' if running else '未运行'}")
    if pid:
        print(f"进程 PID: {pid}")
    if meta:
        print(f"采集状态: {meta['status']} ({meta['controller']})")
        if meta.get("statusDetail"):
            print(f"状态说明: {meta['statusDetail']}")
        print(f"数据更新: {meta['generatedAt']} (记录行数: {meta['rowCount']})")
    else:
        print("数据文件: 尚未生成")
    return 0


def cmd_stop() -> int:
    if not is_lock_held(LOCK_PATH):
        print("采集器当前未运行。")
        if os.path.exists(STOP_PATH):
            try:
                os.remove(STOP_PATH)
            except OSError:
                pass
        return 0

    pid = read_pid(PID_PATH)
    with open(STOP_PATH, "w", encoding="utf-8") as f:
        f.write("stop\n")

    for _ in range(20):
        time.sleep(0.2)
        if not is_lock_held(LOCK_PATH):
            print("采集器已安全停止并保存数据。")
            return 0

    if pid:
        subprocess.run(
            ["taskkill", "/F", "/PID", str(pid)],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=False,
        )
        time.sleep(0.3)
    try:
        if os.path.exists(STOP_PATH):
            os.remove(STOP_PATH)
    except OSError:
        pass
    print("采集器已停止。")
    return 0


def cmd_toggle_startup() -> int:
    startup_dir = os.path.join(
        os.environ.get("APPDATA", ""),
        r"Microsoft\Windows\Start Menu\Programs\Startup",
    )
    lnk_path = os.path.join(startup_dir, STARTUP_LNK_NAME)
    if os.path.exists(lnk_path):
        os.remove(lnk_path)
        print(f"已取消开机自启（已删除：{lnk_path}）")
        return 0

    script_path = os.path.abspath(__file__)
    target = PYTHONW_EXE if os.path.exists(PYTHONW_EXE) else sys.executable
    ps_cmd = (
        "$ws = New-Object -ComObject WScript.Shell; "
        f"$s = $ws.CreateShortcut('{lnk_path.replace(chr(39), chr(39)*2)}'); "
        f"$s.TargetPath = '{target.replace(chr(39), chr(39)*2)}'; "
        f"$s.Arguments = '\"{script_path.replace(chr(39), chr(39)*2)}\"'; "
        f"$s.WorkingDirectory = '{APP_DIR.replace(chr(39), chr(39)*2)}'; "
        "$s.Description = 'Clash Traffic Stats Collector'; "
        "$s.Save()"
    )
    res = subprocess.run(
        ["powershell", "-NoProfile", "-Command", ps_cmd],
        capture_output=True,
        text=True,
        check=False,
    )
    if res.returncode != 0:
        print("设置开机自启失败：", res.stderr.strip())
        return 1
    print(f"已开启开机自启（已创建：{lnk_path}）")
    return 0


def cmd_self_test() -> int:
    snapshots = [
        {
            "connections": [
                {
                    "id": "c1",
                    "upload": 1000,
                    "download": 5000,
                    "chains": ["日本JP-HY2", "节点选择"],
                    "metadata": {"process": "chrome.exe", "host": "should-not-store.example"},
                },
                {
                    "id": "c2",
                    "upload": 200,
                    "download": 300,
                    "chains": ["DIRECT"],
                    "metadata": {"process": "Weixin.exe"},
                },
            ]
        },
        {
            "connections": [
                {
                    "id": "c1",
                    "upload": 1500,
                    "download": 7000,
                    "chains": ["日本JP-HY2", "节点选择"],
                    "metadata": {"process": "chrome.exe", "host": "should-not-store.example"},
                },
                {
                    "id": "c2",
                    "upload": 450,
                    "download": 900,
                    "chains": ["DIRECT"],
                    "metadata": {"process": "Weixin.exe"},
                },
                {
                    "id": "c3",
                    "upload": 100,
                    "download": 400,
                    "chains": ["新加坡SG-A", "自动选择"],
                    "metadata": {"process": "chrome.exe"},
                },
                {
                    "id": "c4",
                    "upload": 999,
                    "download": 8888,
                    "chains": ["REJECT"],
                    "metadata": {"process": "adtracker.exe"},
                },
                {
                    "id": "c5",
                    "upload": 50,
                    "download": 150,
                    "chains": ["日本JP-HY2", "节点选择"],
                    "metadata": {"process": "", "processPath": r"C:\Apps\app.exe"},
                },
            ]
        },
    ]
    idx_box = [0]
    auth_seen = []

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            auth_seen.append(self.headers.get("Authorization"))
            if self.path != "/connections":
                self.send_response(404)
                self.end_headers()
                return
            snap = snapshots[min(idx_box[0], len(snapshots) - 1)]
            idx_box[0] += 1
            data = json.dumps(snap).encode("utf-8")
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def log_message(self, format, *args):
            return

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    t = threading.Thread(target=server.serve_forever, daemon=True)
    t.start()

    with tempfile.TemporaryDirectory() as tmpdir:
        db_path = os.path.join(tmpdir, "traffic.db")
        js_path = os.path.join(tmpdir, "stats-data.js")
        fake_verge = os.path.join(tmpdir, "verge")
        os.makedirs(fake_verge)

        # Verify non-loopback rejection
        with open(os.path.join(fake_verge, "clash-verge.yaml"), "w", encoding="utf-8") as f:
            f.write("external-controller: '0.0.0.0:9097'\nsecret: 'abc'\n")
        _, _, _, allowed = read_clash_api_config(fake_verge)
        assert allowed is False, "Non-loopback host must be rejected"

        # Verify config auto-discovery fallback to config.yaml
        with open(os.path.join(fake_verge, "clash-verge.yaml"), "w", encoding="utf-8") as f:
            f.write("external-controller: ''\nsecret: 'ignored'\n")
        with open(os.path.join(fake_verge, "config.yaml"), "w", encoding="utf-8") as f:
            f.write(f"external-controller: 127.0.0.1:{port}\nsecret: 'test-secret'\n")
        h, p, sec, allowed = read_clash_api_config(fake_verge)
        assert (h, p, sec, allowed) == ("127.0.0.1", port, "test-secret", True), (
            f"Unexpected config: {(h, p, sec, allowed)}"
        )

        db = init_db(db_path)
        tracker = TrafficTracker()
        hc = None
        try:
            hc, snap1 = fetch_connections(hc, h, p, sec)
            tracker.process_snapshot(snap1)
            hc, snap2 = fetch_connections(hc, h, p, sec)
            tracker.process_snapshot(snap2)
            flush_pending(db, tracker.pending)
            export_stats_js(db, js_path, "connected", f"{h}:{p}", "")
        finally:
            if hc is not None:
                hc.close()
            server.shutdown()
            server.server_close()

        assert auth_seen == ["Bearer test-secret", "Bearer test-secret"], f"Auth mismatch: {auth_seen}"

        today = datetime.date.today().isoformat()
        rows = db.execute(
            "SELECT day, app, proxy_up, proxy_down, direct_up, direct_down FROM daily_app_traffic ORDER BY app"
        ).fetchall()
        db.close()

        expected = [
            (today, "Weixin.exe", 0, 0, 250, 600),
            (today, "app.exe", 50, 150, 0, 0),
            (today, "chrome.exe", 600, 2400, 0, 0),
        ]
        assert rows == expected, f"SQLite mismatch:\n  got:      {rows}\n  expected: {expected}"

        with open(js_path, "r", encoding="utf-8") as f:
            js_text = f.read()
        assert "should-not-store.example" not in js_text, "Hostname leaked into stats-data.js!"
        assert js_text.startswith("window.CLASH_TRAFFIC_DATA = ") and js_text.rstrip().endswith(";")
        parsed = json.loads(js_text[len("window.CLASH_TRAFFIC_DATA = "):].rstrip().rstrip(";"))
        assert parsed["status"] == "connected"
        assert len(parsed["rows"]) == 3

    print("SELF-TEST PASSED: seeding, deltas, proxy/direct/reject classification, privacy, loopback guard, and stats-data.js verified.")
    return 0


def run_collector() -> int:
    lock_fh = acquire_lock(LOCK_PATH)
    if lock_fh is None:
        return 0

    try:
        with open(PID_PATH, "w", encoding="utf-8") as f:
            f.write(str(os.getpid()))
    except OSError:
        pass

    db = init_db(DB_PATH)
    tracker = TrafficTracker()
    http_conn: http.client.HTTPConnection | None = None
    last_status = ""
    last_detail = ""
    last_flush = 0.0
    controller_label = "127.0.0.1:9097"

    try:
        # Remove stale stop marker if present at fresh startup
        if os.path.exists(STOP_PATH):
            try:
                os.remove(STOP_PATH)
            except OSError:
                pass

        export_stats_js(db, STATS_JS_PATH, "waiting_api", controller_label, "正在检测 Clash Verge 外部控制接口...")
        last_status = "waiting_api"
        last_flush = time.monotonic()

        while True:
            if os.path.exists(STOP_PATH):
                try:
                    os.remove(STOP_PATH)
                except OSError:
                    pass
                flush_pending(db, tracker.pending)
                export_stats_js(db, STATS_JS_PATH, "stopped", controller_label, "采集器已手动停止")
                return 0

            host, port, secret, allowed = read_clash_api_config()
            controller_label = f"{host}:{port}"

            if not allowed:
                status = "waiting_api"
                detail = f"出于安全限制，仅允许连接本机回环地址，已拒绝：{controller_label}"
                tracker.reset_stream()
                if status != last_status or detail != last_detail:
                    flush_pending(db, tracker.pending)
                    export_stats_js(db, STATS_JS_PATH, status, controller_label, detail)
                    last_status, last_detail = status, detail
                    last_flush = time.monotonic()
                time.sleep(RETRY_INTERVAL)
                continue

            try:
                http_conn, payload = fetch_connections(http_conn, host, port, secret)
                tracker.process_snapshot(payload)
                status = "connected"
                detail = ""
                sleep_sec = POLL_INTERVAL
            except Exception as exc:
                if http_conn is not None:
                    try:
                        http_conn.close()
                    except Exception:
                        pass
                    http_conn = None
                tracker.reset_stream()
                status = "waiting_api"
                err_msg = str(exc)
                if "401" in err_msg:
                    detail = "外部控制密钥鉴权失败（HTTP 401），请确认 Clash Verge 已保存密钥后重试"
                else:
                    detail = f"等待连接 {controller_label}（{err_msg}）"
                sleep_sec = RETRY_INTERVAL

            now = time.monotonic()
            if status != last_status or detail != last_detail or (now - last_flush) >= FLUSH_INTERVAL:
                flush_pending(db, tracker.pending)
                export_stats_js(db, STATS_JS_PATH, status, controller_label, detail)
                last_status, last_detail = status, detail
                last_flush = now

            time.sleep(sleep_sec)
    finally:
        if http_conn is not None:
            try:
                http_conn.close()
            except Exception:
                pass
        try:
            flush_pending(db, tracker.pending)
        except Exception:
            pass
        try:
            db.close()
        except Exception:
            pass
        try:
            if os.path.exists(PID_PATH):
                os.remove(PID_PATH)
        except OSError:
            pass
        try:
            lock_fh.seek(0)
            msvcrt.locking(lock_fh.fileno(), msvcrt.LK_UNLCK, 1)
        except OSError:
            pass
        lock_fh.close()


def main() -> int:
    if len(sys.argv) > 1:
        arg = sys.argv[1].lower()
        if arg == "--status":
            return cmd_status()
        if arg == "--stop":
            return cmd_stop()
        if arg == "--toggle-startup":
            return cmd_toggle_startup()
        if arg == "--self-test":
            return cmd_self_test()
        print("用法: collector.pyw [--status | --stop | --toggle-startup | --self-test]")
        return 1
    return run_collector()


if __name__ == "__main__":
    sys.exit(main())
