"""Windows x64 的 C 接口走查。只依赖标准库，不加载游戏或额外图形框架。"""
import ctypes as c
from pathlib import Path
from struct import pack, unpack_from
import time


class Bridge:
    def __init__(self, dll):
        self.lib = c.CDLL(str(Path(dll).resolve()))
        self.entry = self.lib.mw_render_v1
        self.result = c.create_string_buffer(736)
        self.host = None
        self.buffers = []
        self.sequence = 0
        self.frame = 0

    def span(self, data):
        if not data:
            return bytes(16)
        buf = c.create_string_buffer(data)
        self.buffers.append(buf)
        return pack("<QQ", c.addressof(buf), len(data))

    def call(self, op, data=b"", *, abi=1):
        code = self.entry(abi, op, self.host, data, len(data), self.result, 736)
        self.buffers.clear()
        self.name = self.result[136:].split(b"\0")[0].decode("utf8", errors="replace")
        if code:
            raise RuntimeError(f"native op {op} returned {code} {self.name}")
        if op in (1, 8):
            self.host = c.c_void_p.from_buffer_copy(self.result)
        self.serial, self.completed = unpack_from("<QQ", self.result, 8)
        self.transferred = unpack_from("<Q", self.result, 48)[0]
        self.width, self.height = unpack_from("<II", self.result, 72)
        self.capture = unpack_from("<Q", self.result, 64)[0]
        self.flags = unpack_from("<I", self.result, 96)[0]
        self.failures = unpack_from("<I", self.result, 100)[0]
        self.tiles = unpack_from("<II", self.result, 104)
        self.groups = unpack_from("<II", self.result, 112)
        self.drawn = unpack_from("<II", self.result, 704)
        self.gpu, self.submit, self.wait, self.upload = unpack_from("<4f", self.result, 120)

    def configure(self, width, height, eyes, mask=b"", flags=10):
        self.eyes = eyes
        self.call(4 if self.host else 1, pack("<QIIII", 0, width*eyes, height,
                  flags | (4 if eyes == 2 else 0), 0) + self.span(mask))

    def close(self):
        if self.host:
            self.call(6)
            self.host = None

    def send(self, data, capture=True, *, view=None, ui_count=0):
        self.frame += 1
        patches, rows, counts, hand, ui, lamps = data
        if patches:
            self.sequence += 1
        changes = b"".join(pack("<II", pool, start) + self.span(b) for pool, start, b in patches)
        delta = pack("<QQ", 1, self.sequence) + self.span(changes)
        labels = pack("<QQQ", self.frame, 20*self.frame, self.frame if capture else 0)
        width = self.width // self.eyes
        aspect = width / self.height
        camera = [
            (1, 0, 0, 0), (0, 1, 0, 0), (0, 0, 1, 200),
            (.19, .42, .75, .9), (.66, .82, .95, 40), (.4, .8, .45, 90),
            (self.frame/50, 0, 0, 0), counts, (len(hand)//32, ui_count, width, self.height),
            (1, 0, 0, 0), (0, 0, 1, 0), (1, 1, 0, 0), (.5, .67, .81, 0),
            (0, 0, 0, len(lamps)//32), (0,)*4, (0,)*4,
        ]
        for eye in range(2):
            offset = (.032 if eye == 0 else -.032) if self.eyes == 2 else 0
            camera += [(1, 0, 0, offset), (0, 1, 0, 0), (0, 0, 1, 0), (aspect, aspect, 1, 1)]
        for index, value in (view or {}).items():
            camera[index] = value
        self.call(2, delta + labels + b"".join(pack("<4f", *r) for r in camera)
                  + self.span(rows) + self.span(hand) + self.span(ui) + self.span(lamps))

    def pixels(self, size=None):
        timeout = time.monotonic() + 10
        while not self.capture or self.completed < self.serial:
            if time.monotonic() > timeout:
                raise TimeoutError("missing frame receipt")
            self.call(3)
            time.sleep(.001)
        width, height = size or (self.width, self.height)
        buf = c.create_string_buffer(width * height * 4)
        self.call(5, pack("<QQQ", self.capture, c.addressof(buf), len(buf)))
        return buf.raw


def scene(color=0xff2729ed):
    vertices = b"".join(pack("<3f4BH2B", x, y, 1, 5, u, v, 0, 0, 0, 255)
                        for x, y, u, v in [(-.19, -.3, 0, 1), (.19, -.3, 1, 1),
                                            (.19, .3, 1, 0), (-.19, .3, 0, 0)])
    tiles = pack("<9I", 8, 1, 0, 0, 0, 0, 0, 0, color)
    changes = [(0, 0, vertices), (1, 0, pack("<6I", 0, 1, 2, 2, 3, 0)), (2, 0, tiles)]
    obj = pack("<16f4I", 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 1, .6, 0, 0, 6, 0)
    return changes, obj, (1, 0, 0, 1), b"", b"", b""
