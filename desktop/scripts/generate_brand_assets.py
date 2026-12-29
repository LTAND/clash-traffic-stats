#!/usr/bin/env python3
"""Generate unified brand logo assets for Clash Traffic Stats using Python stdlib only.

Outputs:
  - assets/brand/logo.svg
  - assets/brand/logo-256.png
  - desktop/assets/logo.svg
  - desktop/assets/icon.ico      (16, 32, 48, 256 px PNG-in-ICO frames)
  - desktop/assets/icon-256.png  (256x256 PNG for Linux hicolor icon)
  - desktop/assets/AppIcon.icns  (macOS ICNS with 16/32/128/256/512 px PNG chunks)
  - desktop/assets/tray-32.rgba  (32x32x4 = 4096 bytes raw RGBA for tray_icon)
"""

from __future__ import annotations

import math
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BRAND_DIR = ROOT / "assets" / "brand"
DESKTOP_ASSETS = ROOT / "desktop" / "assets"

LOGO_SVG = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64" fill="none">
  <defs>
    <linearGradient id="bgGrad" x1="6" y1="4" x2="58" y2="60" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#172554"/>
      <stop offset="48%" stop-color="#0F172A"/>
      <stop offset="100%" stop-color="#0B1120"/>
    </linearGradient>
    <linearGradient id="proxyGrad" x1="36" y1="8" x2="52" y2="48" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#60A5FA"/>
      <stop offset="100%" stop-color="#2563EB"/>
    </linearGradient>
    <linearGradient id="directGrad" x1="12" y1="20" x2="28" y2="54" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#34D399"/>
      <stop offset="100%" stop-color="#059669"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="60" height="60" rx="15" fill="url(#bgGrad)" stroke="#1E3A8A" stroke-width="2"/>
  <path d="M16 32 A16 16 0 0 1 32 16" stroke="#3B82F6" stroke-width="3.2" stroke-linecap="round" stroke-opacity="0.45"/>
  <path d="M48 32 A16 16 0 0 1 32 48" stroke="#10B981" stroke-width="3.2" stroke-linecap="round" stroke-opacity="0.45"/>
  <rect x="14" y="30" width="9" height="19" rx="4.5" fill="url(#directGrad)"/>
  <rect x="27.5" y="15" width="9" height="34" rx="4.5" fill="url(#proxyGrad)"/>
  <rect x="41" y="23" width="9" height="26" rx="4.5" fill="#60A5FA"/>
</svg>
"""


def clamp01(v: float) -> float:
    return 0.0 if v < 0.0 else (1.0 if v > 1.0 else v)


def lerp(a: float, b: float, t: float) -> float:
    return a + (b - a) * t


def lerp_rgb(c0: tuple[float, float, float], c1: tuple[float, float, float], t: float) -> tuple[float, float, float]:
    t = clamp01(t)
    return (lerp(c0[0], c1[0], t), lerp(c0[1], c1[1], t), lerp(c0[2], c1[2], t))


def sd_rounded_rect(x: float, y: float, cx: float, cy: float, hw: float, hh: float, r: float) -> float:
    dx = abs(x - cx) - (hw - r)
    dy = abs(y - cy) - (hh - r)
    outside = math.hypot(max(dx, 0.0), max(dy, 0.0))
    inside = min(max(dx, dy), 0.0)
    return outside + inside - r


def over(
    dst_r: float,
    dst_g: float,
    dst_b: float,
    dst_a: float,
    src_r: float,
    src_g: float,
    src_b: float,
    src_a: float,
) -> tuple[float, float, float, float]:
    out_a = src_a + dst_a * (1.0 - src_a)
    if out_a <= 1e-6:
        return (0.0, 0.0, 0.0, 0.0)
    out_r = (src_r * src_a + dst_r * dst_a * (1.0 - src_a)) / out_a
    out_g = (src_g * src_a + dst_g * dst_a * (1.0 - src_a)) / out_a
    out_b = (src_b * src_a + dst_b * dst_a * (1.0 - src_a)) / out_a
    return (out_r, out_g, out_b, out_a)


def sample_logo(u: float, v: float) -> tuple[float, float, float, float]:
    """Sample logo in normalized 64x64 coordinate space."""
    x = u * 64.0
    y = v * 64.0
    aa = 0.6

    # Background rounded squircle: rect(2, 2, 60, 60, r=15)
    d_bg = sd_rounded_rect(x, y, 32.0, 32.0, 30.0, 30.0, 15.0)
    bg_alpha = clamp01(0.5 - d_bg / aa)
    if bg_alpha <= 0.0:
        return (0.0, 0.0, 0.0, 0.0)

    gt = clamp01((x - 6.0) / 52.0 * 0.5 + (y - 4.0) / 56.0 * 0.5)
    if gt < 0.48:
        br, bg, bb = lerp_rgb((23, 37, 84), (15, 23, 42), gt / 0.48)
    else:
        br, bg, bb = lerp_rgb((15, 23, 42), (11, 17, 32), (gt - 0.48) / 0.52)

    r, g, b, a = br, bg, bb, bg_alpha

    # Subtle cobalt inner rim (stroke-width 2 centered at d_bg = 0)
    d_rim = abs(d_bg + 0.8) - 1.0
    rim_a = clamp01(0.5 - d_rim / aa) * bg_alpha
    if rim_a > 0.0:
        r, g, b, a = over(r, g, b, a, 30.0, 58.0, 138.0, rim_a * 0.9)

    # Dual subtle orbital arcs (radius 16, width 3.2)
    dx = x - 32.0
    dy = y - 32.0
    dist_c = math.hypot(dx, dy)
    arc_band = abs(dist_c - 16.0) - 1.6
    # Top-left arc: proxy (blue)
    if dx <= 0.0 and dy <= 0.0:
        arc_a = clamp01(0.5 - arc_band / aa) * 0.42
        if arc_a > 0.0:
            r, g, b, a = over(r, g, b, a, 59.0, 130.0, 246.0, arc_a)
    # Bottom-right arc: direct (emerald)
    if dx >= 0.0 and dy >= 0.0:
        arc_a = clamp01(0.5 - arc_band / aa) * 0.42
        if arc_a > 0.0:
            r, g, b, a = over(r, g, b, a, 16.0, 185.0, 129.0, arc_a)

    # Bar 1 (Direct - Emerald): x=14..23, y=30..49, r=4.5
    d_b1 = sd_rounded_rect(x, y, 18.5, 39.5, 4.5, 9.5, 4.5)
    a_b1 = clamp01(0.5 - d_b1 / aa)
    if a_b1 > 0.0:
        c1r, c1g, c1b = lerp_rgb((52, 211, 153), (5, 150, 105), (y - 30.0) / 19.0)
        r, g, b, a = over(r, g, b, a, c1r, c1g, c1b, a_b1)

    # Bar 2 (Proxy - Cobalt Blue): x=27.5..36.5, y=15..49, r=4.5
    d_b2 = sd_rounded_rect(x, y, 32.0, 32.0, 4.5, 17.0, 4.5)
    a_b2 = clamp01(0.5 - d_b2 / aa)
    if a_b2 > 0.0:
        c2r, c2g, c2b = lerp_rgb((96, 165, 250), (37, 99, 235), (y - 15.0) / 34.0)
        r, g, b, a = over(r, g, b, a, c2r, c2g, c2b, a_b2)

    # Bar 3 (Total/Peak - Sky Blue): x=41..50, y=23..49, r=4.5
    d_b3 = sd_rounded_rect(x, y, 45.5, 36.0, 4.5, 13.0, 4.5)
    a_b3 = clamp01(0.5 - d_b3 / aa)
    if a_b3 > 0.0:
        c3r, c3g, c3b = lerp_rgb((147, 197, 253), (59, 130, 246), (y - 23.0) / 26.0)
        r, g, b, a = over(r, g, b, a, c3r, c3g, c3b, a_b3)

    return (r, g, b, a)


def render_rgba(size: int, supersample: int = 4) -> bytes:
    buf = bytearray(size * size * 4)
    inv_ss2 = 1.0 / float(supersample * supersample)
    for y in range(size):
        for x in range(size):
            # Premultiplied accumulation for clean alpha edges
            pr = pg = pb = pa = 0.0
            for sy in range(supersample):
                v = (y + (sy + 0.5) / supersample) / size
                for sx in range(supersample):
                    u = (x + (sx + 0.5) / supersample) / size
                    sr, sg, sb, sa = sample_logo(u, v)
                    pr += sr * sa
                    pg += sg * sa
                    pb += sb * sa
                    pa += sa
            pa *= inv_ss2
            idx = (y * size + x) * 4
            if pa > 1e-5:
                r = min(255, max(0, round((pr * inv_ss2) / pa)))
                g = min(255, max(0, round((pg * inv_ss2) / pa)))
                b = min(255, max(0, round((pb * inv_ss2) / pa)))
                a = min(255, max(0, round(pa * 255.0)))
                buf[idx] = r
                buf[idx + 1] = g
                buf[idx + 2] = b
                buf[idx + 3] = a
    return bytes(buf)


def png_chunk(chunk_type: bytes, data: bytes) -> bytes:
    crc = zlib.crc32(chunk_type + data) & 0xFFFFFFFF
    return struct.pack(">I", len(data)) + chunk_type + data + struct.pack(">I", crc)


def encode_png(size: int, rgba: bytes) -> bytes:
    raw_rows = bytearray()
    stride = size * 4
    for y in range(size):
        raw_rows.append(0)  # Filter type None
        raw_rows.extend(rgba[y * stride : (y + 1) * stride])
    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    idat = zlib.compress(bytes(raw_rows), level=9)
    return b"\x89PNG\r\n\x1a\n" + png_chunk(b"IHDR", ihdr) + png_chunk(b"IDAT", idat) + png_chunk(b"IEND", b"")


def encode_ico(frames: list[tuple[int, bytes]]) -> bytes:
    header = struct.pack("<HHH", 0, 1, len(frames))
    entries = bytearray()
    offset = 6 + 16 * len(frames)
    payload = bytearray()
    for sz, png in frames:
        dim = 0 if sz >= 256 else sz
        entries.extend(struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(png), offset))
        payload.extend(png)
        offset += len(png)
    return header + bytes(entries) + bytes(payload)


def encode_icns(chunks: list[tuple[bytes, bytes]]) -> bytes:
    body = bytearray()
    for os_type, png in chunks:
        assert len(os_type) == 4
        body.extend(struct.pack(">4sI", os_type, 8 + len(png)))
        body.extend(png)
    return struct.pack(">4sI", b"icns", 8 + len(body)) + bytes(body)


def main() -> None:
    BRAND_DIR.mkdir(parents=True, exist_ok=True)
    DESKTOP_ASSETS.mkdir(parents=True, exist_ok=True)

    (BRAND_DIR / "logo.svg").write_text(LOGO_SVG, encoding="utf-8")
    (DESKTOP_ASSETS / "logo.svg").write_text(LOGO_SVG, encoding="utf-8")

    # 32x32 raw RGBA for tray_icon
    tray_rgba = render_rgba(32, supersample=4)
    assert len(tray_rgba) == 32 * 32 * 4
    (DESKTOP_ASSETS / "tray-32.rgba").write_bytes(tray_rgba)

    # Render PNG frames once for ICO, Linux PNG, and macOS ICNS
    png_by_size: dict[int, bytes] = {}
    for sz in (16, 32, 48, 128, 256, 512):
        ss = 4 if sz <= 48 else (2 if sz <= 256 else 1)
        rgba = tray_rgba if sz == 32 else render_rgba(sz, supersample=ss)
        png_by_size[sz] = encode_png(sz, rgba)

    (BRAND_DIR / "logo-256.png").write_bytes(png_by_size[256])
    (DESKTOP_ASSETS / "icon-256.png").write_bytes(png_by_size[256])
    (DESKTOP_ASSETS / "icon.ico").write_bytes(
        encode_ico([(sz, png_by_size[sz]) for sz in (16, 32, 48, 256)])
    )
    (DESKTOP_ASSETS / "AppIcon.icns").write_bytes(
        encode_icns(
            [
                (b"icp4", png_by_size[16]),
                (b"icp5", png_by_size[32]),
                (b"ic07", png_by_size[128]),
                (b"ic08", png_by_size[256]),
                (b"ic09", png_by_size[512]),
            ]
        )
    )

    print("Generated brand assets:")
    for p in [
        BRAND_DIR / "logo.svg",
        BRAND_DIR / "logo-256.png",
        DESKTOP_ASSETS / "logo.svg",
        DESKTOP_ASSETS / "icon.ico",
        DESKTOP_ASSETS / "icon-256.png",
        DESKTOP_ASSETS / "AppIcon.icns",
        DESKTOP_ASSETS / "tray-32.rgba",
    ]:
        print(f"  - {p.relative_to(ROOT)} ({p.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
