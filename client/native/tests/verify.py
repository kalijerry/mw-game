"""以真实光栅结果核对双目投影、分块派发和精确遮罩。"""
from harness import Bridge, scene
from struct import pack, pack_into
import sys


def check(h, w, height, eyes, masks):
    h.configure(w, height, eyes, masks)
    h.send(scene())
    rgba = h.pixels()
    assert not h.failures, h.failures
    assert h.drawn == (1, 0), h.drawn
    centers = []
    for eye in range(eyes):
        expected, red = set(), []
        for y in range(height):
            for x in range(w):
                offset = ((y * eyes + eye) * w + x) * 4
                rgb = rgba[offset:offset+3]
                shown = not masks or bool(masks[(height*eye + y) * w + x])
                if shown:
                    expected.add((x//16, y//16))
                    assert any(rgb), (eye, x, y, "missing")
                else:
                    assert not any(rgb), (eye, x, y, "outside", rgb)
                if rgb[0] > 2 * rgb[1]:
                    red.append(x)
        assert h.groups[eye] == h.tiles[eye] == len(expected), (expected, h.groups, h.tiles)
        if expected:
            assert red, "missing world geometry"
            centers.append(sum(red) / len(red))
    if len(centers) == 2:
        assert centers[0] - centers[1] >= 3, centers
    print("eyes", eyes, "size", w, height, "visible groups", h.groups, "of",
          eyes * ((w+15)//16) * ((height+15)//16), "centers", centers, "gpu", h.gpu)
    return rgba


def reject_writes(h, expected):
    # 连同要求扩容的重叠写入一起拒收。随后沿用旧资源仍应得到相同画面。
    for seq, at, error in [(0, [], "Old scene"), (h.sequence+1, [9<<20, 9<<20], "Overlapping"),
                           (h.sequence+1, [0xfffffffc], "storage limit")]:
        changes = b"".join(pack("<II", 0, pos) + h.span(bytes(8)) for pos in at)
        try:
            h.call(7, pack("<QQ", 1, seq) + h.span(changes))
            raise AssertionError("bad delta accepted")
        except RuntimeError as e:
            assert error in str(e), e
        h.send(([], *scene()[1:]))
        assert h.pixels() == expected and not h.failures
    print("rejected stale, overlapping and oversized deltas")


def moving(h):
    # 旋转复用全部在途槽，让动态行变化的同时核对上传实际字节和 GPU 输出。
    changes, obj, _, *rest = scene()
    count = 137
    prefix = bytes((count-1)*80)
    counts = (count, 0, 0, 1)
    steady = ([], prefix + obj, counts, *rest)
    h.send((changes, *steady[1:]))
    original = h.pixels()
    for _ in range(3):
        h.send(steady)
        assert h.pixels() == original
    assert h.transferred == 384
    offset = (.125, -.125, .25)
    h.send(steady, view={0: (1, 0, 0, offset[0]), 1: (0, 1, 0, offset[1]),
                         7: (count, 0, offset[2], 1)})
    shifted = h.pixels()
    assert h.transferred == 384 and shifted != original
    last = bytearray(obj)
    for i, shift in enumerate(offset):
        pack_into("<f", last, 16*i+12, shift)
        pack_into("<f", last, 48+4*i, shift + (i == 2))
    for _ in range(3):
        h.send(([], prefix + bytes(last), counts, *rest))
        assert h.pixels() == shifted
        assert h.transferred == 384 + 80, h.transferred
    assert not h.failures
    print("moving eye 384, one changed row", h.transferred)


def main(dll):
    h = Bridge(dll)
    w, height = 319, 179
    try:
        try:
            h.call(1, abi=777)
            raise AssertionError("ABI mismatch accepted")
        except RuntimeError as e:
            assert "returned -2" in str(e)
        check(h, w, height, 1, b"")
        h.close()
        check(h, w, height, 2, b"")
        mask = bytes(((x - 160) / (146 - 29 * eye))**2 + ((y - 90) / 85)**2 <= 1
                     for eye in [0, 1] for y in range(height) for x in range(w))
        shown = check(h, w, height, 2, mask)
        assert h.groups[0] != h.groups[1]
        reject_writes(h, shown)
        data = scene()
        for i in range(38):
            h.send(([], *data[1:]), capture=i == 37)
        assert h.pixels() == shown
        check(h, w, height, 2, mask[:w*height] + bytes(w*height))
        check(h, w, height, 2, bytes(w*height*2))
        check(h, 384, 240, 2, b"")
        moving(h)
    finally:
        h.close()


if __name__ == "__main__":
    main(sys.argv[1])
