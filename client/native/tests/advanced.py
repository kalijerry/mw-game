"""本机真实 GPU 的逐眼分块、命中、历史和加速结构走查。无窗口，不修改游戏存档。"""
import argparse
import json
import os
from pathlib import Path
from struct import pack, pack_into
import tempfile
import time

from harness import Bridge, scene

W, H = 183, 103
N = W * H
SUN = {5: (0., .6, -.8, 90.)}


def rows(log):
    return [json.loads(line) for line in log.read_text(encoding="utf8").splitlines()]


def open_host(path, name, **env):
    file = path / (name + ".jsonl")
    os.environ.update(MW_NATIVE_PACK="advanced", MW_NATIVE_DETAIL=str(file),
                      MW_NATIVE_DEV="0", MW_NATIVE_RAYQUERY="1", MW_NATIVE_QUALITY="3",
                      MW_NATIVE_DENOISE="1", MW_NATIVE_TAA="1", MW_NATIVE_SCALE="100",
                      MW_NATIVE_HDR="0", MW_NATIVE_SR="0", MW_NATIVE_FG="0", MW_NATIVE_DEBUG="0")
    os.environ.update({"MW_NATIVE_"+key: str(value) for key, value in env.items()})
    return Bridge(args.dll), file


def check_masks(path):
    h, log = open_host(path, "mask", DEBUG=10, TAA=0)
    view = {19: (2.1, 1.5, .8, 1.2), 23: (1.4, 2.2, 1.3, .7), **SUN}
    single = bytearray(2*N)
    single[N+W*(H//2)+W//2] = 1
    patterns = [bytes([1])*(2*N), bytes(N)+bytes([1])*N, bytes(2*N), bytes(single),
                bytes((x+y+eye) % 2 for eye in (0, 1) for y in range(H) for x in range(W)),
                bytes([1])*N+bytes(N), bytes([1])*(2*N)]
    full = None
    batch = scene()
    try:
        for i, mask in enumerate(patterns):
            h.configure(W, H, 2, mask)
            h.send(batch if i == 0 else ([], *batch[1:]), view=view)
            pixels = h.pixels()
            assert h.groups == h.tiles and not h.failures
            full = full or pixels
            for eye in range(2):
                for y in range(H):
                    for x in range(W):
                        p = ((y*2+eye)*W+x)*4
                        expected = full[p:p+3] if mask[eye*N + y*W+x] else bytes(3)
                        assert pixels[p:p+3] == expected, (i, x, y, eye)
    finally:
        h.close()
    done = rows(log)
    assert len(done) == len(patterns)
    for row, mask in zip(done, patterns):
        assert row["query"] and not row["history"]
        for eye in range(2):
            pixels = sum(mask[eye*N:(eye+1)*N])
            counts = row["counts"][eye*8:eye*8+8]
            assert counts[0] == counts[6] == pixels
            assert counts[7] == row["tiles"][eye]
            if not pixels:
                assert not any(counts)
    print("双目非对称、空眼、孔洞、单点、重显与全屏材质逐像素一致")


def check_motion(path):
    h, log = open_host(path, "motion")
    data = scene()
    same = ([], *data[1:])
    try:
        h.configure(639, 355, 1)
        h.send(data, view=SUN)
        original = h.pixels()
        h.send(same, view={0: (1, 0, 0, -.05), **SUN})
        assert h.pixels() != original
        moved = bytearray(data[1])
        pack_into("<f", moved, 12, .18)
        h.send(([], bytes(moved), *data[2:]), view=SUN)
        h.pixels()
        vertex = bytearray(data[0][0][2])
        pack_into("<f", vertex, 0, -.28)
        h.send(([(0, 0, bytes(vertex))], *data[1:]), view=SUN)
        h.pixels()
        h.send(([(1, 0, pack("<6I", 0, 1, 3, 1, 2, 3))], *data[1:]), view=SUN)
        h.pixels()
        h.frame += 1
        h.send(same, view=SUN)
        h.pixels()
        h.send(([], b"", (0, 0, 0, 1), b"", b"", b""), view=SUN)
        empty = h.pixels()
        h.send(same, view=SUN)
        assert h.pixels() != empty and not h.failures
        for i in range(44):
            h.send(same, capture=i == 43, view=SUN)
        h.pixels()
        assert h.serial == h.completed and not h.failures
    finally:
        h.close()
    done = rows(log)
    assert [x["serial"] for x in done] == list(range(1, 53))
    assert done[0]["builds"] == 1 and done[0]["counts"][1] > 0 and done[0]["counts"][3] > 0
    assert done[1]["history"] and not any(done[1][k] for k in ("builds", "updates", "refits"))
    assert done[2]["refits"] == 1 and done[3]["updates"] == 1 and done[4]["builds"] == 1
    assert not done[5]["history"] and not done[6]["query"] and not done[7]["history"]
    assert all(x["history"] and not x["builds"] for x in done[8:])
    print("静态复用、实例变换、同拓扑变形、拆建、跳帧、空场景、连续异步提交通过")


def check_pages(path):
    # 摄像机后方的面不参加光栅绘制，太阳射线仍须命中它。中途切换镂空、变换、重排和拆除。
    patches, base, *_ = scene()
    vertices = bytearray(patches[0][2])
    for i in range(4):
        pack_into("<H", vertices, 20*i+16, 1)
    occluder = bytearray(base)
    pack_into("<f", occluder, 28, 1.125)
    pack_into("<f", occluder, 44, -1.5)
    pack_into("<3f", occluder, 48, 0, 1.125, -.5)
    pack_into("<2I", occluder, 64, 20, 6)
    aside = bytearray(occluder)
    pack_into("<f", aside, 12, 2.)
    second = [(0, 80, bytes(vertices)), (1, 24, patches[1][2])]
    sequence = [base, base+occluder, base+occluder, base+aside, occluder+base, base, base+occluder]
    images = []
    for full in (True, False):
        h, log = open_host(path, "full" if full else "incremental", DEBUG=5, TAA=0, DENOISE=0, QUALITY=2)
        try:
            h.configure(W, H, 1)
            for i, objects in enumerate(sequence):
                changes = list(patches[:2]) if full or i == 0 else []
                if (full and len(objects) > 80) or i in (1, 6):
                    changes += second
                rgba = 0 if i == 2 else 0xffffffff
                changes.append((2, 0, pack("<18I", 16, 1, *([0]*6), 17, 1, *([0]*6), 0xffffffff, rgba)))
                h.send((changes, bytes(objects), (len(objects)//80, 0, 0, 2), b"", b"", b""), view=SUN)
                image = h.pixels()
                assert (image[(N//2)*4] == 0) == (i in (1, 4, 6)), (i, image[(N//2)*4])
                if full:
                    images.append(image)
                else:
                    assert image == images[i], i
                assert not h.failures
        finally:
            h.close()
        done = rows(log)
        assert done[1]["counts"][5] > 0 and done[2]["counts"][5] == 0
        if not full:
            assert done[1]["builds"] == 1 and done[1]["reused_blas"] == 1
            assert done[1]["pages"] == 2 and done[2]["builds"] == 0
            assert done[3]["refits"] and done[4]["reused_blas"] == 2 and done[5]["builds"] == 0
    print("全量与增量命中逐像素一致，视锥外遮挡、透明裁剪、矩阵、行重排和拆建通过")


def check_modes(path):
    for i, mode in enumerate([dict(RAYQUERY=0), dict(QUALITY=0), dict(QUALITY=1), dict(QUALITY=2),
                              dict(QUALITY=4), dict(QUALITY=5), dict(SCALE=67), dict(HDR=1),
                              dict(DENOISE=0, TAA=0), dict(SR=1, FG=1)]):
        h, log = open_host(path, f"mode-{i}", **mode)
        data = scene()
        eyes = 2 if "SR" in mode else 1
        try:
            h.configure(641, 357, eyes)
            for n in range(5):
                h.send(data if n == 0 else ([], *data[1:]), capture=n == 4, view=SUN)
            image = h.pixels()
            assert len(image) == 641*357*4*eyes and any(image) and not h.failures
        finally:
            h.close()
        done = rows(log)
        first, last = done[0], done[-1]
        assert bool(first["query"]) == (mode.get("QUALITY", 3) >= 2 and mode.get("RAYQUERY", 1) != 0)
        if not first["query"]:
            assert not any(first["counts"][1:6]) and not first["as_bytes"] and not first["builds"]
        if mode.get("QUALITY") == 2:
            assert first["counts"][1] and first["counts"][3] == 0
        if mode.get("DENOISE") == 0:
            assert last["counts"][6] == 0 and not last["taa"]
        assert bool(last["hdr"]) == bool(mode.get("HDR")) and not last["fg"]
        assert bool(last["sr"]) == bool(args.sr and mode.get("SR"))
        if "SCALE" in mode:
            assert last["internal"] == [429, 239] and last["output"] == [641, 357]
        if last["sr"]:
            assert last["internal"] == [427, 238] and not last["taa"]
            assert {"upscale0", "upscale1"} <= set(last["steps_ms"])
        print(mode, last["internal"], last["output"], last["counts"][:8])


def wide(path):
    # 257 列乘 256 行超过一维间接派发的上限。大尺寸验收显式开启。
    h, log = open_host(path, "wide", QUALITY=0, DENOISE=0)
    w, height = 4097, 4081
    try:
        h.configure(w, height, 1)
        h.send(scene(), capture=False)
        deadline = time.monotonic()+60
        while h.completed < h.serial:
            assert time.monotonic() < deadline
            h.call(3)
            time.sleep(.01)
        assert h.tiles == h.groups == (257*256, 0) and not h.failures
    finally:
        h.close()
    counts = rows(log)[-1]["counts"]
    assert counts[0] == w*height and counts[7] == 257*256
    print("超过 65535 工作组的分行派发已核对像素和工作组")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("dll", type=Path)
    parser.add_argument("--sr", action="store_true", help="要求构建中有可用的超分模块")
    parser.add_argument("--wide", action="store_true", help="大显存设备额外验收跨行列表")
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        folder = (args.out or Path(tmp)).resolve()
        if args.out:
            folder.mkdir()
        check_masks(folder)
        check_motion(folder)
        check_pages(folder)
        check_modes(folder)
        if args.wide:
            wide(folder)
