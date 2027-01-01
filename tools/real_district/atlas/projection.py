"""街区底图的全球像素坐标。"""
from math import asinh, atan, cos, degrees, pi, radians, sinh, tan

TILE_SIZE = 256
MAX_LATITUDE = 85.0511287798066
EARTH_RADIUS = 6378137


def project(lat: float, lon: float, zoom: int) -> tuple[float, float]:
    """将经纬度转为球面墨卡托像素。经度可展开表示跨日界线的位置。"""
    span = TILE_SIZE * 2 ** zoom
    angle = radians(max(-MAX_LATITUDE, min(MAX_LATITUDE, lat)))
    y = (1 - asinh(tan(angle)) / pi) * span / 2
    return (lon + 180) * span / 360, max(0, min(span, y))


def unproject(x: float, y: float, zoom: int) -> tuple[float, float]:
    """将全球像素转回纬度及 [-180, 180) 内经度。"""
    span = TILE_SIZE * 2 ** zoom
    y = max(0, min(span, y))
    return degrees(atan(sinh(pi * (1 - 2 * y / span)))), (x % span) * 360 / span - 180


def meters_per_pixel(lat: float, zoom: int) -> float:
    """返回目标纬度的局部米制比例。"""
    angle = radians(max(-MAX_LATITUDE, min(MAX_LATITUDE, lat)))
    return 2 * pi * EARTH_RADIUS * cos(angle) / (TILE_SIZE * 2 ** zoom)
