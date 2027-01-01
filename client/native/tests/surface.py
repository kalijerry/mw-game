"""固定几何、照明和颜色，测量同槽粗糙度、发光、高度、法线与透明层。"""
from harness import Bridge, scene
from struct import pack
import sys


def image(h, rough=216, glow=0, height=128, normal=128, cavity=255, alpha=255, plain=False, camera=None):
    changes, obj, counts, hand, ui, lamps = scene()
    rgba = 0x424854 | alpha << 24
    material = pack("<9I", 8, 1, 0 if plain else 9, 0 if plain else 10, 0, 0, 0, 0, rgba)
    material += bytes([rough, 0, glow, height, normal, 128, 0, cavity])
    changes[2] = (2, 0, material)
    view = {5: (0., .28, -.96, 90), 11: (0., 1., 0., 0.)}
    view.update(camera or {})
    if alpha < 255:
        counts = (0, 1, 0, 1)
    h.send((changes, obj, counts, hand, ui, lamps), view=view)
    result = h.pixels()
    assert not h.failures
    return result


def matching_planes(h):
    # 同一组颜色、发光、法线，分别用大图和无损去重后的独立尺寸编码。
    def draw(compact):
        changes, obj, counts, hand, ui, lamps = scene()
        base = [0xff1f2862, 0xff27318e, 0xff536c18, 0xff424152]
        light = [0x801900b0, 0x800000b0, 0x802000b0, 0x800400b0]
        normal = [0xff008080]
        def layer(pixels, w, n):
            return [pixels[(y*w//n)*w + x*w//n] for y in range(n) for x in range(n)]
        c, m, d = (4, 2, 1) if compact else (4, 4, 4)
        words = [8, c, 8+c*c, 8+c*c+m*m, m << 16, d << 16, 1, 1]
        words += layer(base, 2, c) + layer(light, 2, m) + layer(normal, 1, d)
        changes[2] = (2, 0, pack(f"<{len(words)}I", *words))
        h.send((changes, obj, counts, hand, ui, lamps))
        return h.pixels()
    assert draw(False) == draw(True)
    assert not h.failures
    print("verified independent plane sizes")


def main(dll):
    h = Bridge(dll)
    w, height = 256, 192
    offset = (height//2 * w + w//2) * 4
    try:
        h.configure(w, height, 1)
        matching_planes(h)
        baseline = image(h)
        for k, v in [("rough", 35), ("glow", 60), ("height", 235), ("normal", 186),
                     ("cavity", 155), ("alpha", 116), ("plain", True)]:
            now = image(h, **{k: v})
            changed = sum(a != b for a, b in zip(baseline, now))
            print(k, changed, list(now[offset:offset+3]))
            assert changed > 300
            assert now[:4] == baseline[:4]
        assert baseline == image(h)
        night = image(h, camera={3: (.01, .02, .06, .02), 4: (.04, .08, .12, 40)})
        assert sum(night[offset:offset+3]) < sum(baseline[offset:offset+3])
        fog = image(h, camera={4: (.66, .82, .95, .1), 5: (0., .28, -.96, .8)})
        expected = [round(c * 255) for c in (.5, .67, .81)]
        assert all(abs(a-b) <= 1 for a, b in zip(fog[offset:offset+3], expected))
        print("verified lighting, day/night and fog")
    finally:
        h.close()


if __name__ == "__main__":
    main(sys.argv[1])
