"""仅测试构建者明确启用的本地样例。在临时副本中模拟丢失和损坏。"""
import ctypes
import json
from pathlib import Path
import shutil
import sys
import tempfile

from harness import Bridge, scene


def render(h, eyes, requested, expected, counters=True):
    try:
        flags = 2 + 8 * counters + 16 * requested
        h.configure(203, 107, eyes, flags=flags)
        assert bool(h.flags & 16) == expected, (h.flags, expected)
        for i in range(5):
            h.send(scene(), capture=i == 4)
        rgba = h.pixels()
        assert h.failures == 0
        if counters:
            assert h.groups == h.tiles
        return rgba
    finally:
        h.close()


def check(dll, built):
    h = Bridge(dll)
    for eyes in [1, 2]:
        plain = render(h, eyes, False, False)
        sample = render(h, eyes, True, built)
        assert (plain != sample) == built
        assert sample == render(h, eyes, True, built, counters=False)
        assert plain == render(h, eyes, False, False, counters=False)
        print("eyes", eyes, "palette", list(plain[:3]), "requested", list(sample[:3]))
    if not built:
        return
    with tempfile.TemporaryDirectory() as root:
        copy = Path(root) / "native"
        shutil.copytree(dll.parent, copy)
        clone = Bridge(copy / dll.name)
        module = ctypes.CDLL(str(copy / "sample/mw_sky_sample.dll"))
        query = module.studioRenderPass
        query.argtypes = [ctypes.c_uint32]
        query.restype = ctypes.c_void_p
        assert query(1) and not query(2) and not query(0)
        import _ctypes
        _ctypes.FreeLibrary(module._handle)
        del query, module
        # 构建时固定了清单摘要。拒绝与当前构建不匹配的接口、能力、依赖和视图约定。
        manifest = copy / "sample/pass.json"
        valid = manifest.read_bytes()
        for field, value in [("abi", 2), ("contract", 7), ("configVersion", 8),
                             ("requires", ["unsupported"]), ("dependencies", ["missing"]),
                             ("views", {"mode": "single", "maxBatch": 3})]:
            modified = {**json.loads(valid), field: value}
            manifest.write_text(json.dumps(modified), encoding="utf8")
            assert plain == render(clone, 2, True, False)
        manifest.write_bytes(valid)
        print("verified sample ABI, dependencies, requirements and mismatched versions")
        for name in ["sample/mw_sky_sample.dll", "sample/pass.json", "sample_inspect.ir.json"]:
            path = copy / name
            data = path.read_bytes()
            path.unlink()
            assert plain == render(clone, 2, True, False)
            path.write_bytes(data + b" ")
            assert plain == render(clone, 2, True, False)
            path.write_bytes(data)
            print("verified fallback", name)
        assert sample == render(clone, 2, True, True)
        # Windows 会锁住已加载的宿主。先解除最后一个引用。
        _ctypes.FreeLibrary(clone.lib._handle)


if __name__ == "__main__":
    check(Path(sys.argv[1]).resolve(), "--without-sample" not in sys.argv)
