"""本机图形设备上的玩家入口走查。只对构建固定的本地样例做真实加载。"""
import argparse
import ctypes as c
import json
import os
from pathlib import Path
import shutil
from struct import pack, pack_into
from tempfile import TemporaryDirectory

from harness import Bridge, scene


class Player(Bridge):
    def query(self, **request):
        assert not self.host
        buf = c.create_string_buffer(262144)
        self.call(9, self.span(json.dumps(request).encode()) + pack("<QQ", c.addressof(buf), len(buf)))
        return json.loads(buf.value)

    def start(self, settings, eyes=1):
        self.eyes = eyes
        self.call(8, pack("<QIIIIQQ", 0, 510*eyes, 290, 10 | (eyes-1)*4, 0, 0, 0)
                  + self.span(json.dumps(settings).encode()))

    def tune(self, settings):
        self.call(10, self.span(json.dumps(settings).encode()))


def profile(**kwargs):
    return dict(advanced=True, quality=3, exposure=1, scale=100, percent=67, hdr=False, sr=False, fg=False,
                ray=True, taa=True, denoise=True, debug=0, look={}) | kwargs


def rejected(f, part):
    try:
        f()
    except RuntimeError as e:
        assert part in str(e), e
        return
    raise AssertionError(f"未拦截 {part}")


def loaded(name):
    get = c.windll.kernel32.GetModuleHandleW
    get.restype = c.c_void_p
    get.argtypes = [c.c_wchar_p]
    return bool(get(name))


def closed_room():
    changes, obj, _, *rest = scene(0xffd9cbbb)
    quad = bytearray(changes[0][2])
    for i, (x, y) in enumerate([(-20, -20), (20, -20), (20, 20), (-20, 20)]):
        pack_into("<2f", quad, 20*i, x, y)
    changes[0] = (0, 0, bytes(quad))
    near = bytearray(obj)
    pack_into("<4f", near, 48, 0, 0, 1, 30)
    rear = bytearray(near)
    pack_into("<f", rear, 44, -1.35)
    pack_into("<f", rear, 56, -.35)
    return (changes, bytes(near+rear), (2, 0, 0, 1), *rest)


def bounces(dll, tmp):
    file = tmp/"room.jsonl"
    os.environ["MW_NATIVE_DETAIL"] = str(file)
    q = Player(dll)
    frame = closed_room()
    try:
        q.start(profile(quality=4, debug=16))
        for quality in (4, 5):
            q.tune(profile(quality=quality, debug=16))
            q.send(frame if quality == 4 else ([], *frame[1:]))
            assert any(q.pixels()) and not q.failures
    finally:
        q.close()
    rows = [json.loads(line) for line in file.read_text().splitlines()]
    medium, film = (r["counts"][3] for r in rows)
    print("同尺寸封闭房间的超高与影视漫反射查询", medium, film)
    assert medium > 0 and 4 * medium < film <= 6 * medium


def scaling(dll, tmp):
    for percent, eyes in [(75, 1), (34, 1), (67, 2), (100, 1)]:
        file = tmp/f"scale-{percent}.jsonl"
        os.environ["MW_NATIVE_DETAIL"] = str(file)
        q = Player(dll)
        settings = profile(output=[641*eyes, 357], sr=True, percent=percent, quality=3)
        meta = q.query(op="reconstruction")
        assert len(meta["files"]) == 4 and not loaded("mw_reconstruct.dll")
        rejected(lambda: q.start(settings | {"approval": "changed"}), "approval")
        assert not loaded("libxess.dll") and not loaded("mw_reconstruct.dll")
        settings["approval"] = meta["digest"]
        try:
            q.start(settings, eyes)
            assert q.flags & 64 and loaded("mw_reconstruct.dll")
            data = scene()
            for level in range(6):
                q.tune(settings | {"quality": level})
                q.send(data if not level else ([], *data[1:]))
                assert any(q.pixels(settings["output"])) and not q.failures
        finally:
            q.close()
        assert not loaded("mw_reconstruct.dll")
        records = [json.loads(line) for line in file.read_text().splitlines()]
        assert [r["quality"] for r in records] == list(range(6))
        for r in records:
            assert r["output"] == [641, 357]
            assert r["internal"] == [(n*percent+50)//100 for n in (641, 357)]
            assert r["sr"] and not r["taa"]
        print("六档图像尺寸不变", eyes, percent, records[0]["internal"], records[0]["output"])


def local(dll, sample, tmp):
    q = Player(dll)
    folder = tmp/"目录 测试"
    source = Path(dll).parent
    shutil.copytree(source/".studio", folder/".studio")
    shutil.copytree(sample, folder/"modules")
    pack_file = folder/"lighting.json"
    pack_file.write_text('{"id":"a","id":"b"}')
    rejected(lambda: q.query(op="pack", root=str(folder)), "Duplicate")
    doc = {"format": 1, "id": "test", "base": "light", "version": "1", "name": "测试",
           "extensions": [{"slot": 0, "manifest": "modules/pass.json", "required": False}]}
    pack_file.write_text(json.dumps(doc))
    path = folder/"modules/pass.json"
    manifest = json.loads(path.read_bytes())
    main = folder/"modules"/manifest["library"]["file"]
    query = dict(op="palette", root=str(folder), manifest="modules/pass.json")
    approved = q.query(**query)
    lib = main.name
    assert not loaded(lib)
    rejected(lambda: q.query(**(query | {"manifest": "../pass.json"})), "path")
    plan = profile(advanced=False, folder=str(folder), pack=doc, plans={}, modules=[
        {"slot": 0, "manifest": "modules/pass.json", "approval": approved["digest"]}])
    original = main.read_bytes()
    main.write_bytes(original+b"changed")
    rejected(lambda: q.start(plan), "mismatch")
    main.write_bytes(original)
    path.write_text(json.dumps(manifest | {"implementation": "2.0"}))
    rejected(lambda: q.start(plan), "approval")
    assert not loaded(lib)
    path.write_bytes((sample/"pass.json").read_bytes())
    try:
        q.start(plan)
        assert q.flags & 2048 and loaded(lib)
        q.send(scene())
        assert any(q.pixels()) and not q.failures
    finally:
        q.close()
    assert not loaded(lib)
    print("静态检查、换文件、换版本、实际装卸通过")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("dll", type=Path)
    parser.add_argument("--sample", type=Path)
    parser.add_argument("--sr", action="store_true")
    args = parser.parse_args()
    with TemporaryDirectory() as directory:
        folder = Path(directory)
        os.environ.update(MW_NATIVE_SR="1", MW_NATIVE_FG="1", MW_NATIVE_PACK="base")
        bounces(args.dll, folder)
        if args.sr:
            scaling(args.dll, folder)
        os.environ.pop("MW_NATIVE_DETAIL", None)
        if args.sample:
            local(args.dll, args.sample, folder)
