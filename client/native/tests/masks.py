"""左右眼视锥、任意遮罩、光照、手持物、透明层和界面裁剪的实测。"""
from struct import pack
import sys

from harness import Bridge, scene


W, H = 183, 103
N = W * H


def pixel(image, eye, x, y):
    p = ((y * 2 + eye) * W + x) * 4
    return image[p:p+3]


def frame(h, mask, batch, *, view=None, ui_count=0):
    h.configure(W, H, 2, mask)
    h.send(batch, view=view, ui_count=ui_count)
    image = h.pixels()
    assert not h.failures
    for eye in range(2):
        visible = set()
        for y in range(H):
            for x in range(W):
                expected = mask[eye * N + y * W + x] != 0
                if expected:
                    visible.add((x // 16, y // 16))
                actual = any(pixel(image, eye, x, y))
                assert actual == expected, (x, y, eye, actual, expected)
        assert h.groups[eye] == h.tiles[eye] == len(visible), (eye, h.groups, h.tiles)
    return image


def projections(h):
    visible = bytes([255]) * (N * 2)
    # 左右视锥边界、眼间距、垂直主点偏移分别影响目标的屏幕坐标。
    view = {19: (2.1, 1.5, .8, 1.2), 23: (1.4, 2.2, 1.3, .7)}
    image = frame(h, visible, scene(), view=view)
    for eye in range(2):
        left, right, bottom, top = view[19 + eye * 4]
        origin = .032 if eye == 0 else -.032
        target = ((left + origin) * W / (left + right), top * H / (bottom + top))
        red = []
        for y in range(H):
            for x in range(W):
                r, g, _ = pixel(image, eye, x, y)
                if r > 2 * g:
                    red.append((x+.5, y+.5))
        assert red
        center = tuple(sum(axis) / len(axis) for axis in zip(*red))
        assert max(abs(a-b) for a, b in zip(target, center)) < .6, (target, center)
        print("projection", eye, "expected", target, "visible", center)
    try:
        h.send(scene(), view={23: (0, 1, 1, 1)})
        raise AssertionError("invalid eye field accepted")
    except RuntimeError as e:
        assert "field of view" in str(e)
    try:
        h.configure(W, H, 2, visible[:-1])
        raise AssertionError("truncated mask accepted")
    except RuntimeError as e:
        assert "mask" in str(e)
    h.send(scene(), view=view)
    assert h.pixels() == image


def layers(h):
    sparse = bytearray(2 * N)
    for i in [0, W - 1, W * (H - 1), N - 1, W * 15 + 15, W * 16 + 16]:
        sparse[N + i] = 7
    frame(h, bytes(sparse), scene())
    assert h.groups == (0, 5)
    # 按像素交错的遮罩，即使整个分块都活跃，光栅边界仍必须精确。
    mask = bytes((x + y + eye) % 2 for eye in (0, 1) for y in range(H) for x in range(W))
    changes, obj, counts, _, _, _ = scene(0x9a3231ed)
    glass = changes, obj, (0, 1, 0, 1), b"", b"", b""
    back = frame(h, mask, glass)
    assert h.drawn == (0, 1)
    lamps = pack("<8f", 0, 0, 1, .16, 0, 8, 0, 0)
    lit = frame(h, mask, (*glass[:-1], lamps))
    assert all(pixel(lit, i, 91+i, 52)[1] > pixel(back, i, 91+i, 52)[1] for i in range(2))
    assert pixel(back, 0, 81, 62) == pixel(lit, 0, 81, 62)
    changes.append((3, 0, pack("<II", 0xff19e21a, 0xffce1829)))
    indices = [0, 1, 2, 2, 3, 0]
    corners = [(0, 0), (1, 0), (1, 1), (0, 1)]
    hand = b"".join(pack("<6f2I", corners[i][0]*6-3, corners[i][1]*4-2, -1.,
                         1., .5, .5, 0, 65537) for i in indices)
    ui = pack("<6I", *indices) + b"".join(
        pack("<4f4I4f", x*W, y*H, .5, .5, 0xffffffff, 1, 1, 1, 11, 12, W-13, H-14)
        for x, y in corners)
    batch = changes, obj, counts, hand, ui, lamps
    result = frame(h, mask, batch, ui_count=6, view={11: (1, .1, 0, .9)})
    for eye in range(2):
        for y in range(H):
            for x in range(W):
                if not mask[eye*N + y*W + x]:
                    continue
                overlay = 11 <= x < W-13 and 12 <= y < H-14
                expected = bytes([41, 24, 206] if overlay else [26, 226, 25])
                assert pixel(result, eye, x, y) == expected, (eye, x, y)
    frame(h, bytes(2*N), batch, ui_count=6)
    assert h.groups == (0, 0)
    print("verified sparse masks, lamps, glass, hand, UI and empty view")


def wide(h):
    # 65,537 个可见分块要求跨行派发，末行补齐的工作组不能写入相邻图层。
    width, height = 4097, 2048
    row = bytes([1]) * (width - 1) + b"\0"
    mask = bytearray(row * (2 * height))
    mask[width - 1] = 255
    h.configure(width, height, 2, bytes(mask))
    h.send(scene())
    rgba = h.pixels()
    assert h.groups == h.tiles == (32769, 32768), (h.groups, h.tiles)
    assert not h.failures
    for eye in (0, 1):
        for y in (0, 1, height - 1):
            end = ((2*y + eye + 1) * width - 1) * 4
            assert any(rgba[end-4:end-1])
            assert any(rgba[end:end+3]) == (eye == 0 and y == 0)
    print("verified two dispatch rows", h.groups)


def main(path):
    h = Bridge(path)
    try:
        projections(h)
        layers(h)
        wide(h)
    finally:
        h.close()


if __name__ == "__main__":
    main(sys.argv[1])
