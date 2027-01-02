"""Windows x64 独立呈现走查。由运行库反馈实际呈现数，不能以接收的渲染帧数代替。"""
import argparse
import ctypes as c
from ctypes import wintypes as w
import json
import os
from pathlib import Path
import time
from struct import pack

from harness import Bridge, scene


def present(dll, frames, dimensions, validate, resize=False, cuts=False):
    user = c.WinDLL("user32", use_last_error=True)
    user.CreateWindowExW.restype = w.HWND
    user.CreateWindowExW.argtypes = [w.DWORD, w.LPCWSTR, w.LPCWSTR, w.DWORD, c.c_int, c.c_int,
                                     c.c_int, c.c_int, w.HWND, w.HMENU, w.HINSTANCE, c.c_void_p]
    user.DestroyWindow.argtypes = [w.HWND]
    user.SetWindowPos.argtypes = [w.HWND, w.HWND, c.c_int, c.c_int, c.c_int, c.c_int, w.UINT]
    user.ShowWindow.argtypes = [w.HWND, c.c_int]
    user.PeekMessageW.argtypes = [c.POINTER(w.MSG), w.HWND, w.UINT, w.UINT, w.UINT]
    width, height = dimensions
    changes = {frames//3: (width + 96, height + 64), 2*frames//3: dimensions} if resize else {}
    expected = []
    hwnd = user.CreateWindowExW(0x08000080, "STATIC", "本机呈现走查", 0x80000000, 24, 24,
                                width, height, None, None, None, None)
    if not hwnd:
        raise c.WinError(c.get_last_error())
    h = Bridge(dll)
    try:
        user.ShowWindow(hwnd, 4)
        h.eyes = 1
        def configure(op, size):
            h.call(op, pack("<QIIIIQQ", hwnd, *size, 10 if validate else 8, 0, 0, 0))

        configure(1, dimensions)
        data = scene()
        msg = w.MSG()
        start = time.perf_counter()
        for i in range(frames):
            while user.PeekMessageW(c.byref(msg), None, 0, 0, 1):
                user.TranslateMessage(c.byref(msg))
                user.DispatchMessageW(c.byref(msg))
            if i in changes:
                configure(4, (0, 0))
                assert not h.width and not h.height
                width, height = changes[i]
                if not user.SetWindowPos(hwnd, None, 0, 0, width, height, 0x16):
                    raise c.WinError(c.get_last_error())
                configure(4, (width, height))
                assert (h.width, h.height) == (width, height)
            if cuts and i == 5:
                h.frame += 1
            dt = {8: 0, 11: .42}.get(i, 1/60) if cuts else 1/60
            h.send(data if i == 0 else ([], *data[1:]), capture=i+1 == frames,
                   view={0: (1, 0, 0, (i % 120-60) * .0025), 14: (0, dt, 0, 0)})
            expected.append(((width, height), i == 0 or i in changes or (cuts and i in (5, 11)),
                             0 < dt < .25))
            time.sleep(max(0, start + (i+1)/60 - time.perf_counter()))
        assert any(h.pixels()) and not h.failures
        return expected
    finally:
        h.close()
        user.DestroyWindow(hwnd)


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("dll", type=Path)
    p.add_argument("detail", type=Path)
    p.add_argument("--frames", type=int, default=90)
    p.add_argument("--size", type=int, nargs=2, default=[1280, 720])
    p.add_argument("--without-sr", action="store_true")
    p.add_argument("--without-fg", action="store_true")
    p.add_argument("--resize", action="store_true")
    p.add_argument("--cuts", action="store_true")
    p.add_argument("--expect", choices=["both", "sr", "fg", "none"], help="回退检查时显式指定期望的有效模块")
    p.add_argument("--validate", action="store_true")
    args = p.parse_args()
    if args.frames < 16 or min(args.size) <= 0:
        p.error("至少提交 16 帧且宽高必须为正数")
    if args.detail.exists():
        p.error("详情文件必须是新路径")
    os.environ.update(MW_NATIVE_PACK="advanced", MW_NATIVE_FG="0" if args.without_fg else "1", MW_NATIVE_DETAIL=str(args.detail.resolve()),
                      MW_NATIVE_SR="0" if args.without_sr else "1")
    expected = present(args.dll, args.frames, args.size, args.validate, args.resize, args.cuts)
    rows = [json.loads(line) for line in args.detail.read_text().splitlines()]
    assert [r["serial"] for r in rows] == list(range(1, args.frames+1)), "提交与退休不一一对应"
    print("渲染", len(rows), "呈现", sum(x["presented"] for x in rows),
          "生成", sum(x["generated"] for x in rows), "结果码", sorted(set(x["fg_result"] for x in rows)))
    fg = args.expect in ("both", "fg") if args.expect else not args.without_fg
    sr = args.expect in ("both", "sr") if args.expect else not args.without_sr
    for row, (size, reset, active) in zip(rows, expected, strict=True):
        assert (row["sr"], row["fg"]) == (sr, fg), "有效功能与预期不同"
        assert row["modules"] == int(fg or sr) and row["pass_instances"] == int(fg) + int(sr)
        assert row["fg_active"] == (fg and active and row["history"])
        assert tuple(row["output"]) == tuple(size)
        if reset:
            assert not row["history"]
        submits = row["graph_submits"] if fg else 0
        assert row["external_submits"] == row["external_waits"] == submits
        if not row["fg_active"]:
            assert not row["generated"]
    if fg:
        assert any(x["generated"] > 0 for x in rows), "没有生成帧回执"
