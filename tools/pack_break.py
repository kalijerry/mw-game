"""Block breaking crack overlay textures for the default resource pack.

Generates 10 cumulative 16x16 RGBA pixel-art fracture stages (`break_stage_0`
through `break_stage_9`) radiating asymmetrically from an off-center impact
point at (6, 8). Each stage strictly builds on the previous one with crisp
1px dark charcoal fissures, restrained crevice AO shadows at bends and
junctions, and sharp 1px lower-right bevel highlights for 3D readability across
bright, mid-tone, and dark blocks. Larger sizes use nearest-neighbor scaling.
"""
from PIL import Image

from pack_palette import TILE, h

STAGES = 10
ORIGIN = (6, 8)
CORE_RGB = (14, 16, 20)
RIM_RGB = (22, 24, 30)
BEVEL_RGB = (220, 228, 238)

# Cumulative fracture core pixels added at each stage (0..9).
# Radiates asymmetrically as a 3-ray impact star expanding into jagged
# 1px stepped trunks, hairline forks, and connecting shard bridges while
# keeping open corners so the underlying block stays recognizable at stage 9.
_CORE_ADDITIONS = (
    # Stage 0: tiny crisp 3-ray off-center impact notch (~5% visible coverage).
    ((6, 8), (7, 7), (5, 8), (6, 9), (8, 6)),
    # Stage 1: asymmetric initial legs (long up-right, short left & down-left).
    ((9, 6), (4, 7), (5, 10), (7, 9)),
    # Stage 2: crooked trunks lengthen; down-right branch sprouts.
    ((10, 5), (3, 6), (4, 11), (8, 9)),
    # Stage 3: sharp hairline forks split off primary trunks.
    ((10, 4), (9, 5), (3, 7), (9, 10), (5, 11)),
    # Stage 4: upper/right arms push outward; left fork climbs.
    ((11, 3), (8, 4), (2, 5), (4, 5), (10, 10), (4, 12)),
    # Stage 5: long fracture arms reach toward borders; pocket chips slightly.
    ((12, 2), (8, 3), (11, 4), (1, 5), (3, 12), (10, 11), (11, 9), (6, 7)),
    # Stage 6: branching web spans mid-tile with clean open stone polygons.
    ((13, 2), (7, 2), (12, 5), (3, 4), (2, 9), (11, 12), (12, 9), (7, 8)),
    # Stage 7: hairline tips approach edges; subtle shard cross-links begin.
    ((14, 1), (7, 1), (13, 5), (0, 4), (2, 3), (2, 13), (1, 9), (12, 13), (13, 8), (6, 4)),
    # Stage 8: dramatic fracture web connects across upper/right/lower plates.
    ((15, 0), (6, 0), (14, 6), (1, 2), (1, 14), (0, 8), (4, 13), (13, 14), (14, 9),
     (5, 5), (11, 6), (11, 7), (8, 12)),
    # Stage 9: near-shattered fracture with organic 2px pocket & clear corners.
    ((15, 6), (15, 10), (0, 14), (4, 14), (9, 13), (9, 14), (14, 14), (6, 12), (7, 12),
     (12, 8), (7, 4), (8, 7), (5, 7), (8, 8)),
)


def _in_bounds(x, y):
    return 0 <= x < TILE and 0 <= y < TILE


def _dist_sq(x, y):
    return (x - ORIGIN[0]) ** 2 + (y - ORIGIN[1]) ** 2


def _core_alpha(x, y):
    """Deeper charcoal near the impact pocket, tapering slightly at outer tips."""
    d2 = _dist_sq(x, y)
    base = 243 if d2 <= 4 else (234 if d2 <= 20 else 222)
    return max(215, min(245, int(round(base + (h(x, y, 91) - 0.5) * 14))))


def _rim_alpha(x, y):
    d2 = _dist_sq(x, y)
    base = 148 if d2 <= 6 else (128 if d2 <= 24 else 110)
    return max(100, min(155, int(round(base + (h(x, y, 137) - 0.5) * 18))))


def _bevel_alpha(x, y):
    d2 = _dist_sq(x, y)
    base = 100 if d2 <= 10 else (92 if d2 <= 28 else 82)
    return max(65, min(105, int(round(base + (h(x, y, 211) - 0.5) * 14))))


def _place(state, pixels, x, y, level):
    """Monotonically upgrades pixel state: 0=empty < 1=bevel < 2=rim < 3=core."""
    if not _in_bounds(x, y) or state[y][x] >= level:
        return False
    state[y][x] = level
    if level == 3:
        pixels[y][x] = (*CORE_RGB, _core_alpha(x, y))
    elif level == 2:
        pixels[y][x] = (*RIM_RGB, _rim_alpha(x, y))
    else:
        pixels[y][x] = (*BEVEL_RGB, _bevel_alpha(x, y))
    return True


def _pick_rim(state, x, y, stage_idx):
    """Picks at most one subtle AO shadow pixel tucked beside inner/trunk cracks."""
    d2 = _dist_sq(x, y)
    if d2 > 16 and h(x, y, 53) > (0.38 if stage_idx >= 6 else 0.48):
        return ()
    has_left = _in_bounds(x - 1, y) and state[y][x - 1] == 3
    has_up = _in_bounds(x, y - 1) and state[y - 1][x] == 3
    if has_left and not has_up:
        return ((x, y - 1),)
    if has_up and not has_left:
        return ((x - 1, y),)
    if not has_left and not has_up:
        return ((x - 1, y),) if (x + y) % 2 == 0 else ((x, y - 1),)
    return ()


def _pick_bevel(state, x, y, stage_idx):
    """Picks one crisp 1px sunlit lip on the lower-right face of a fissure."""
    d2 = _dist_sq(x, y)
    if stage_idx >= 7 and d2 > 36 and h(x, y, 179) > 0.65:
        return ()
    has_right = _in_bounds(x + 1, y) and state[y][x + 1] == 3
    has_down = _in_bounds(x, y + 1) and state[y + 1][x] == 3
    if not has_down and (has_right or h(x, y, 71) >= 0.42):
        return ((x, y + 1),)
    if not has_right:
        return ((x + 1, y),)
    return ()


def _build_stage_images():
    """Builds the 10 cumulative 16x16 crack images with strict monotonic growth."""
    state = [[0] * TILE for _ in range(TILE)]
    pixels = [[(0, 0, 0, 0)] * TILE for _ in range(TILE)]
    images = []

    for stage_idx, additions in enumerate(_CORE_ADDITIONS):
        new_cores = [(x, y) for x, y in additions if _place(state, pixels, x, y, 3)]

        # Subtle crevice AO along shadowed inner walls (kept restrained so 1px
        # hairline fissures stay razor-sharp instead of blurring into thick bars).
        for x, y in new_cores:
            for nx, ny in _pick_rim(state, x, y, stage_idx):
                _place(state, pixels, nx, ny, 2)

        # Crisp 1px bevel highlight along sunlit lower-right crack lips.
        for x, y in new_cores:
            for nx, ny in _pick_bevel(state, x, y, stage_idx):
                _place(state, pixels, nx, ny, 1)

        img = Image.new("RGBA", (TILE, TILE))
        img.putdata([px for row in pixels for px in row])
        images.append(img)

    return images


def break_tiles(size=TILE):
    """Returns `{"break_stage_0": img, ..., "break_stage_9": img}` at `size` px square."""
    if size <= 0 or size % TILE:
        raise ValueError("size must be a positive multiple of 16")
    stages = _build_stage_images()
    return {
        f"break_stage_{i}": img if size == TILE else img.resize((size, size), Image.NEAREST)
        for i, img in enumerate(stages)
    }
