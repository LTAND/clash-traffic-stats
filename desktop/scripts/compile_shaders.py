# -*- coding: utf-8 -*-
"""Compile gpui_renderer_d3d11 HLSL shaders to .cso using built-in d3dcompiler_47.dll."""

import ctypes
import glob
import os
import re
import sys

SHADER_MODULES = [
    "quad",
    "opaque_quad",
    "shadow",
    "path_tile",
    "underline",
    "monochrome_sprite",
    "subpixel_sprite",
    "polychrome_sprite",
]
SHADER_STAGES = [("vertex", "vs"), ("fragment", "ps")]

D3D_COMPILE_STANDARD_FILE_INCLUDE = ctypes.c_void_p(1)
D3DCOMPILE_OPTIMIZATION_LEVEL3 = 1 << 15
# Fixed timestamp (2025-01-01T00:00:00Z) so Cargo's rerun-if-changed check
# never falsely rebuilds gpui_renderer_d3d11 after restoring or compiling shaders.
FIXED_MTIME = 1735689600


def _version_key(path: str) -> tuple[int, ...]:
    m = re.search(r"gpui_renderer_d3d11-(\d+(?:\.\d+)*)", path)
    if not m:
        return (0,)
    return tuple(int(x) for x in m.group(1).split("."))


def find_hlsl_source() -> str:
    cargo_home = os.environ.get("CARGO_HOME") or os.path.join(
        os.path.expanduser("~"), ".cargo"
    )
    pattern = os.path.join(
        cargo_home, "registry", "src", "index.crates.io-*", "gpui_renderer_d3d11-*", "src", "shaders.hlsl"
    )
    matches = sorted(glob.glob(pattern), key=_version_key, reverse=True)
    if not matches:
        raise FileNotFoundError(
            f"Could not find gpui_renderer_d3d11/src/shaders.hlsl under {pattern}"
        )
    return matches[0]


def read_blob(blob_ptr: ctypes.c_void_p) -> bytes:
    """Read bytes from an ID3DBlob* via COM vtable and call Release()."""
    if not blob_ptr or not blob_ptr.value:
        return b""
    vtable_ptr = ctypes.cast(blob_ptr, ctypes.POINTER(ctypes.POINTER(ctypes.c_void_p))).contents
    get_ptr_fn = ctypes.WINFUNCTYPE(ctypes.c_void_p, ctypes.c_void_p)(vtable_ptr[3])
    get_size_fn = ctypes.WINFUNCTYPE(ctypes.c_size_t, ctypes.c_void_p)(vtable_ptr[4])
    release_fn = ctypes.WINFUNCTYPE(ctypes.c_ulong, ctypes.c_void_p)(vtable_ptr[2])
    try:
        data_ptr = get_ptr_fn(blob_ptr)
        size = int(get_size_fn(blob_ptr))
        if not data_ptr or size <= 0:
            return b""
        return ctypes.string_at(data_ptr, size)
    finally:
        release_fn(blob_ptr)


def main() -> int:
    if os.name != "nt":
        print("This script requires Windows d3dcompiler_47.dll.", file=sys.stderr)
        return 1

    desktop_dir = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    out_dir = os.path.join(desktop_dir, "target", "gpui-shaders")
    os.makedirs(out_dir, exist_ok=True)

    hlsl_path = find_hlsl_source()
    print(f"HLSL source: {hlsl_path}")
    print(f"Output dir:  {out_dir}")

    d3d = ctypes.WinDLL("d3dcompiler_47.dll")
    d3d.D3DCompileFromFile.argtypes = [
        ctypes.c_wchar_p,                    # pFileName
        ctypes.c_void_p,                     # pDefines
        ctypes.c_void_p,                     # pInclude
        ctypes.c_char_p,                     # pEntrypoint
        ctypes.c_char_p,                     # pTarget
        ctypes.c_uint,                       # Flags1
        ctypes.c_uint,                       # Flags2
        ctypes.POINTER(ctypes.c_void_p),     # ppCode
        ctypes.POINTER(ctypes.c_void_p),     # ppErrorMsgs
    ]
    d3d.D3DCompileFromFile.restype = ctypes.c_long

    total = 0
    for module in SHADER_MODULES:
        for entry_suffix, file_suffix in SHADER_STAGES:
            entry = f"{module}_{entry_suffix}".encode("ascii")
            profile = f"{file_suffix}_4_1".encode("ascii")
            out_name = f"{module}_{file_suffix}.cso"
            out_path = os.path.join(out_dir, out_name)

            code_blob = ctypes.c_void_p()
            err_blob = ctypes.c_void_p()
            hr = d3d.D3DCompileFromFile(
                hlsl_path,
                None,
                D3D_COMPILE_STANDARD_FILE_INCLUDE,
                entry,
                profile,
                D3DCOMPILE_OPTIMIZATION_LEVEL3,
                0,
                ctypes.byref(code_blob),
                ctypes.byref(err_blob),
            )

            err_bytes = read_blob(err_blob)
            code_bytes = read_blob(code_blob)

            if hr != 0:
                msg = err_bytes.decode("utf-8", errors="replace").strip()
                print(
                    f"FAIL {out_name} (HRESULT=0x{hr & 0xFFFFFFFF:08X}):\n{msg}",
                    file=sys.stderr,
                )
                return 1

            if len(code_bytes) < 4 or code_bytes[:4] != b"DXBC":
                print(f"FAIL {out_name}: invalid DXBC output ({len(code_bytes)} bytes)", file=sys.stderr)
                return 1

            with open(out_path, "wb") as f:
                f.write(code_bytes)
            os.utime(out_path, (FIXED_MTIME, FIXED_MTIME))
            print(f"  OK {out_name:<28} {len(code_bytes):>6} bytes (DXBC)")
            total += 1

    # Record matched gpui_renderer_d3d11 crate directory and shader count.
    crate_dir_name = os.path.basename(os.path.dirname(os.path.dirname(hlsl_path)))
    stamp_path = os.path.join(out_dir, "shaders.stamp")
    with open(stamp_path, "w", encoding="utf-8", newline="\n") as f:
        f.write(f"crate={crate_dir_name}\ncount={total}\n")
    os.utime(stamp_path, (FIXED_MTIME, FIXED_MTIME))

    # Pin directory mtime last (creating files above updates the directory mtime).
    os.utime(out_dir, (FIXED_MTIME, FIXED_MTIME))

    print(f"SUCCESS: compiled {total} shader objects to {out_dir}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
