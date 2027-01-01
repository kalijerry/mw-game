"""选区与原生场地的米制边界。"""

LEGACY = 500, 500
CONTEXT_HALO = 240
RELIEF_HALO = 128


def validate(extent):
    if (not isinstance(extent, (tuple, list)) or len(extent) != 2
            or any(type(side) is not int or side < 2 or side % 2 for side in extent)):
        raise ValueError('东西宽和南北长须为至少 2 米的偶数')
    return tuple(extent)


def city_scale(extent):
    w, h = validate(extent)
    return max(w, h) > 4096 or w*h > 8_000_000


def field(extent):
    width, depth = validate(extent)
    return LEGACY if width <= LEGACY[0] and depth <= LEGACY[1] else (width, depth)


def bounds(extent):
    width, depth = validate(extent)
    return -width // 2, -depth // 2, width // 2, depth // 2
