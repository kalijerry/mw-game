"""The patterns of `pack_masonry` above 16 px. Same names and arguments, so a table of blocks can be drawn
with either; joints get thinner, stones get chipped edges and faces get the grain of their material."""
import math

import pack_fine_terrain as ground
from pack_fine_terrain import chip, lit, noise, tile
from pack_masonry import DARK, LIGHT
from pack_palette import RAMPS, TILE, blend, centered, h, mixed, pick


class FineMasonry:
    """The patterns for tiles of `size` pixels."""

    def __init__(self, size):
        self.size, self.px = size, TILE / size

    def _tile(self, color):
        return tile(self.size, color)

    def _face(self, r, seed, v, x, y, xd, yd, down, along, high, wide):
        """One block of a course: a lit edge above and to the left, a dark one below, specks on its face."""
        px = self.px
        fine = centered(noise(xd, yd, seed + 7, 2), 0.1) + centered(noise(xd, yd, seed + 9, 0.5), 0.08)
        c = pick(r, v + fine)
        if down < px or along < px:
            return mixed(c, r[4], 0.5)
        if down > high - px or along > wide - px:
            return mixed(c, r[0], 0.35)
        return c

    def _course(self, r, seed, high, wide, joint, v, vary, corner):
        """Running courses `high` tall of blocks `wide` long."""
        def color(xd, yd, x, y):
            row = int(yd // high)
            shifted = xd + row % 2 * wide / 2
            number, along, down = int(shifted % TILE // wide), shifted % wide, yd % high
            w, t = wide - joint, high - joint
            nick = min(along, w - along) + min(down, t - down)
            chipped = nick < corner * h(number * 4 + (along > w / 2) * 2 + (down > t / 2), row, seed + 5)
            if along >= w or down >= t or chipped:
                return pick(r, 0.08)
            return self._face(r, seed, v + centered(h(number, row, seed), vary), x, y, xd, yd, down, along, t, w)
        return self._tile(color)

    def bricks(self, r, seed):
        return self._course(r, seed, 4, 8, max(self.px, 0.75), 0.54, 0.34, 0.9)

    def ashlar(self, r, seed):
        return self._course(r, seed, 8, 16, max(self.px, 0.6), 0.54, 0.2, 1.3)

    def cobbles(self, r, seed):
        def color(xd, yd, x, y):
            tone, dx, dy, gap = chip(xd + centered(noise(xd, yd, seed + 6, 2), 0.7), yd + centered(noise(xd, yd, seed + 8, 2), 0.7), seed, 16 / 3)
            if gap < 0.85:
                return pick(r, 0.08)
            v = 0.42 + tone * 0.26 + 0.18 * lit(dx, dy, 3.4) + centered(h(x, y, seed + 3), 0.12) + centered(noise(xd, yd, seed + 4, 1), 0.14)
            return pick(r, v - (0.14 if gap < 0.85 + self.px and dx + dy > 0 else 0))
        return self._tile(color)

    def tiles(self, r, seed, n=8, other=None):
        def color(xd, yd, x, y):
            col, row, a, b = int(xd // n), int(yd // n), xd % n, yd % n
            c, edge = other if other and (col + row) % 2 else r, n - max(self.px, 0.6)
            if a >= edge or b >= edge:
                return pick(r, 0.1)
            v = 0.6 + centered(h(col, row, seed), 0.16) 
            base = pick(c, v)
            if a < self.px or b < self.px:
                return mixed(base, LIGHT, 0.22)
            if a > edge - self.px or b > edge - self.px:
                return mixed(base, DARK, 0.16)
            shine = 1.6 < a + b < 2.6 and a < 2 or 3.4 < a + b < 3.4 + 1.5 * self.px and 0.8 < a < 2.6  # a glint in the glaze
            return mixed(base, LIGHT, 0.34) if shine else base
        return self._tile(color)

    def smooth(self, r, seed):
        def color(xd, yd, x, y):
            v = 0.5 + centered(noise(xd, yd, seed, 2), 0.2) + centered(noise(xd, yd, seed + 3, 1), 0.14) + centered(h(x, y, seed + 1), 0.16)
            pore = h(x, y, seed + 4) > 0.988
            return self._rim(mixed(blend(r, round(v * 12) / 12), r[0], 0.45 if pore else 0), x, y)
        return self._tile(color)

    def _rim(self, c, x, y):
        """A panel edge one fine pixel wide."""
        far = self.size - 1
        if x == 0 or y == 0:
            return mixed(c, LIGHT, 0.2)
        return mixed(c, DARK, 0.24) if x == far or y == far else c

    def veined(self, r, seed):
        def color(xd, yd, x, y):
            v = 0.74 + centered(noise(xd, yd, seed, 4), 0.2) + centered(noise(xd, yd, seed + 2, 1), 0.08) + centered(h(x, y, seed + 1), 0.05)
            bend = noise(xd, yd, seed + 3, 4) * 6 + noise(xd, yd, seed + 4, 1) * 0.8
            near = min((xd + yd + bend + 8) % 16, 16 - (xd + yd + bend + 8) % 16)
            side = min((xd - yd + bend * 1.3) % 16, 16 - (xd - yd + bend * 1.3) % 16)
            faint = noise(xd, yd, seed + 5, 4)
            if near < 0.55:
                v -= 0.44
            elif near < 1.0:
                v -= 0.2
            elif side < 0.4 and faint > 0.45:
                v -= 0.26
            return blend(r, round(max(0, min(1, v)) * 12) / 12)
        return self._tile(color)

    def plate(self, r, seed):
        size = self.size

        def color(xd, yd, x, y):
            stroke = h((x + int(h(y, 0, seed + 2) * size)) % size // (3 * size // TILE), y, seed)
            c = blend(r, 0.5 + centered(stroke, 0.2) + centered(noise(xd, yd, seed + 3, 4), 0.1))
            for cx, cy in ((2.5, 2.5), (13.5, 2.5), (2.5, 13.5), (13.5, 13.5)):
                dx, dy = xd - cx, yd - cy
                if math.hypot(dx, dy) < 0.95:
                    return r[4] if dx + dy < 0 else r[3] if dx + dy < 0.7 else r[2]
                if math.hypot(dx - 0.45, dy - 0.45) < 1:
                    return r[0]
            near = min(x, y, size - 1 - x, size - 1 - y)
            if near == size // TILE:  # a pressed line inside the edge
                return mixed(c, r[0], 0.3)
            return self._rim(c, x, y) if near else mixed(c, LIGHT, 0.3) if x == 0 or y == 0 else mixed(c, DARK, 0.4)
        return self._tile(color)

    def grate(self, r, seed):
        def color(xd, yd, x, y):
            a, b = xd % 4, yd % 4
            if a >= 1.75 and b >= 1.75:
                return mixed(r[0], DARK, 0.75 if a < 2.3 or b < 2.3 else 0.55)
            if a < 1.75 and b < 1.75:  # welded crossing
                return pick(r, 0.86 if a + b < 1.2 else 0.62)
            across = a if b >= 1.75 else b
            return pick(r, (0.8 if across < 0.55 else 0.55 if across < 1.2 else 0.26) + centered(h(x, y, seed), 0.1))
        return self._tile(color)

    def pillar(self, r, seed):
        def color(xd, yd, x, y):
            if yd < 2 or yd >= 14:
                down = yd if yd < 2 else yd - 14
                v = 0.62 + centered(h(x // 3, y, seed), 0.08) + (0.24 if down < self.px else -0.34 if down > 2 - self.px else 0)
                return pick(r, v)
            a = (xd + 0.5) % 4 / 4
            v = 0.52 + 0.34 * math.sin(a * math.tau - 0.6) - (0.3 if a > 1 - self.px / 4 else 0)
            shade = -0.2 if yd < 2 + self.px else 0  # under the capital
            return pick(r, v + shade + centered(h(x, round(yd * 2) // 3, seed + 1), 0.12))
        return self._tile(color)

    def chiseled(self, r, seed, accent=None):
        def color(xd, yd, x, y):
            d = max(abs(xd - 8), abs(yd - 8))
            c = pick(r, 0.55 + centered(noise(xd, yd, seed + 2, 1), 0.12) + centered(h(x, y, seed), 0.1))
            above = xd - 8 < 8 - yd  # the half that faces the light
            for groove in (6.6, 3.6):
                if groove - max(self.px, 0.6) < d <= groove:
                    return pick(r, 0.1)
                if groove < d <= groove + self.px or groove - 2 * self.px - 0.1 < d <= groove - max(self.px, 0.6):
                    return mixed(c, LIGHT if above == (d < groove) else DARK, 0.24)
            if d <= 2 and accent:
                return blend(accent, 0.95 - 0.16 * d)
            return self._rim(c, x, y)
        return self._tile(color)

    def cracked(self, base, r, seed):
        """A jagged crack that forks, with a lit lip on its right side."""
        img, k = base.copy(), self.size // TILE
        at, dark = (5 + h(0, 0, seed) * 6) * k, set()
        branches = {4 * k: 1, 10 * k: -1}
        for y in range(self.size):
            at = max(k, min(self.size - 1 - k, at + (h(y, 1, seed) - 0.5) * 3.2))
            dark.update((int(at) + i, y) for i in range(2 if h(y // k, 2, seed) > 0.4 else 1))
            if y in branches:
                x, down = at, y
                for i in range(5 * k):
                    x, down = x + branches[y], down + (h(i, y, seed + 3) > 0.45)
                    dark.add((int(x) % self.size, min(self.size - 1, down)))
        for x, y in dark:
            img.putpixel((x, y), r[0])
            if (x + 1, y) not in dark and x + 1 < self.size:
                img.putpixel((x + 1, y), mixed(img.getpixel((x + 1, y)), LIGHT, 0.18))
        return img

    def overgrown(self, base, seed):
        img, moss = base.copy(), RAMPS["leaf"]
        for y in range(self.size):
            for x in range(self.size):
                xd, yd = (x + 0.5) * self.px, (y + 0.5) * self.px
                cover = noise(xd, yd, seed, 4) + 0.3 * noise(xd, yd, seed + 1, 1) + 0.12 * h(x, y, seed + 2) - yd * 0.035 - 0.62
                if cover > 0:
                    tuft, dx, dy, _ = chip(xd, yd, seed + 3, 1.6)
                    img.putpixel((x, y), pick(moss, 0.34 + tuft * 0.3 + 0.2 * lit(dx, dy, 1) + min(0.1, cover)))
                elif cover > -0.05:
                    img.putpixel((x, y), mixed(img.getpixel((x, y)), DARK, 0.3))
        return img

    def glass(self, r, seed, frame=None):
        edge = frame or r

        def color(xd, yd, x, y):
            near, far = min(xd, yd), TILE - max(xd, yd)
            if near < 1 or far < 1:
                outer = min(near, far) < 0.5
                return pick(edge, (0.8 if outer else 0.6) if near <= far else (0.3 if outer else 0.45))
            streak, along = xd + yd, xd - yd
            for middle, wide, reach in ((9, 0.45, 2.6), (11, 0.3, 3.4), (22.5, 0.35, 2.4)):
                if abs(streak - middle) < wide and abs(along) < reach:
                    return pick(r, 0.95)
            return None
        return self._tile(color)

    def lamp(self, r, seed, glow, dimmest=0.36):
        def color(xd, yd, x, y):
            dx, dy = abs(xd - 8), abs(yd - 8)
            d = max(dx, dy)
            bar = min(abs(dx - 2.5), abs(dy - 2.5))
            if d > 6.5 or bar < 0.45 and d > 1.6:
                c = pick(r, 0.45 + centered(h(x, y, seed), 0.1) + (0.14 if bar < 0.45 and d < 6.5 and (xd * 2) % 1 < 0.5 else 0))
                if 6.5 < d < 6.5 + self.px:
                    return mixed(c, DARK, 0.35)
                return self._rim(c, x, y)
            fade = (math.hypot(xd - 8, yd - 8) / 8.5) ** 1.3
            return blend(glow, max(dimmest, 1 - fade * 0.7 + centered(noise(xd, yd, seed + 1, 1), 0.2) + centered(h(x, y, seed + 2), 0.08)))
        return self._tile(color)

    def glyph(self, base, accent):
        """The carved rune: a glowing groove with a dark upper lip."""
        img, half = base.copy(), 0.5
        lines = (((8.5, 3), (8.5, 13)), ((5, 7), (8.5, 3.5)), ((8.5, 4), (12.5, 8)), ((5, 10.5), (12, 10.5)))

        def away(px, py, line):
            (ax, ay), (bx, by) = line
            t = max(0, min(1, ((px - ax) * (bx - ax) + (py - ay) * (by - ay)) / ((bx - ax) ** 2 + (by - ay) ** 2)))
            return math.hypot(px - ax - t * (bx - ax), py - ay - t * (by - ay))
        for y in range(self.size):
            for x in range(self.size):
                xd, yd = (x + 0.5) * self.px, (y + 0.5) * self.px
                d = min(away(xd, yd, line) for line in lines)
                if d < half:
                    img.putpixel((x, y), pick(accent, 0.9 if d < half / 2 else 0.65))
                elif d < half + self.px and min(away(xd, yd + self.px, line) for line in lines) < half:
                    img.putpixel((x, y), mixed(img.getpixel((x, y)), DARK, 0.5))
        return img

    def bark(self, colors, seed):
        return ground.bark(self.size, colors, seed)

    def boards(self, colors, seed):
        return ground.boards(self.size, colors, seed)

    def cut_end(self, rind, colors, seed):
        return ground.cut_end(self.size, rind, colors, seed)

    def leaf_tile(self, colors, seed, gap=0.27):
        return ground.leaf_tile(self.size, colors, seed, gap)

    def stone(self):
        return ground.stone(self.size)
