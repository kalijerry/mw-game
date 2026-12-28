"""把一份建模软件工程文件画成一张等轴测小图，给美术总目录用。要 Pillow 和 numpy。

只读工程文件本身（长方体、网格、内嵌贴图），不分种类，新增的种类不用改这里。动画按静止姿势画。"""
import base64
import io
import math

import numpy
from PIL import Image

# 看向东南、略向下：看得见北面（正面）、西面和顶面。
RIGHT = numpy.array((-1.0, 0.0, 1.0)) / math.sqrt(2)
UP = numpy.array((1.0, 2.0, 1.0)) / math.sqrt(6)
INTO = numpy.array((1.0, -1.0, 1.0)) / math.sqrt(3)
LIGHT = numpy.array((-0.45, 0.8, -0.4)) / math.sqrt(0.45 ** 2 + 0.8 ** 2 + 0.4 ** 2)
PLAIN = numpy.array([[[150, 150, 156, 255]]], numpy.uint8)


def turned(points, angles, pivot):
    """依次绕 x、y、z 轴转（角度制）。"""
    out = points - pivot
    for axis, angle in enumerate(angles):
        if angle:
            c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
            a, b = [(1, 2), (2, 0), (0, 1)][axis]
            turn = numpy.eye(3)
            turn[a, a] = turn[b, b] = c
            turn[a, b], turn[b, a] = -s, s
            out = out @ turn.T
    return out + pivot


def pictures(model):
    """贴图像素和它的 UV 尺寸，按序号和 uuid 都能取。"""
    out = {}
    for i, texture in enumerate(model.get("textures", [])):
        head, _, data = (texture.get("source") or "").partition(",")
        if not head.startswith("data:image"):
            continue
        with Image.open(io.BytesIO(base64.b64decode(data))) as image:
            pixels = numpy.array(image.convert("RGBA"))
        if texture.get("frame_time") is None and pixels.shape[0] > pixels.shape[1] and pixels.shape[0] % pixels.shape[1] == 0:
            pixels = pixels[: pixels.shape[1]]  # 动画帧条只画第一帧
        size = (texture.get("uv_width") or 16, texture.get("uv_height") or 16)
        out[i] = out[texture.get("uuid", i)] = (pixels, size)
    return out


def cube_faces(element):
    lo, hi = numpy.array(element["from"], float), numpy.array(element["to"], float)
    (x0, y0, z0), (x1, y1, z1) = lo, hi
    # 每面四角：贴图左上、右上、右下、左下。
    corners = {
        "north": [(x1, y1, z0), (x0, y1, z0), (x0, y0, z0), (x1, y0, z0)],
        "south": [(x0, y1, z1), (x1, y1, z1), (x1, y0, z1), (x0, y0, z1)],
        "west": [(x0, y1, z0), (x0, y1, z1), (x0, y0, z1), (x0, y0, z0)],
        "east": [(x1, y1, z1), (x1, y1, z0), (x1, y0, z0), (x1, y0, z1)],
        "up": [(x0, y1, z0), (x1, y1, z0), (x1, y1, z1), (x0, y1, z1)],
        "down": [(x0, y0, z1), (x1, y0, z1), (x1, y0, z0), (x0, y0, z0)],
    }
    for name, face in element.get("faces", {}).items():
        texture = face.get("texture")
        if texture is None or texture is False or name not in corners:
            continue
        points = turned(numpy.array(corners[name]), element.get("rotation") or (0, 0, 0),
                        numpy.array(element.get("origin") or (0, 0, 0), float))
        u0, v0, u1, v1 = face.get("uv") or (0, 0, 16, 16)
        yield points, [(u0, v0), (u1, v0), (u1, v1), (u0, v1)], texture


def mesh_faces(element):
    origin = numpy.array(element.get("origin") or (0, 0, 0), float)
    names = list(element.get("vertices", {}))
    if not names:
        return
    local = numpy.array([element["vertices"][n] for n in names], float)
    world = turned(local, element.get("rotation") or (0, 0, 0), numpy.zeros(3)) + origin
    at = dict(zip(names, world))
    for face in element.get("faces", {}).values():
        ring = face.get("vertices", [])
        if len(ring) < 3 or face.get("texture") is False:
            continue
        uv = face.get("uv", {})
        yield numpy.array([at[n] for n in ring]), [uv.get(n, (0, 0)) for n in ring], face.get("texture")


def faces(model):
    for element in model.get("elements", []):
        if element.get("visibility") is False or element.get("export") is False:
            continue
        yield from (mesh_faces if element.get("type") == "mesh" else cube_faces)(element)


def raster(image, depth, screen, z, uv, pixels, shade):
    """一个三角形，逐像素比远近。"""
    lo = numpy.maximum(numpy.floor(screen.min(0)).astype(int), 0)
    hi = numpy.minimum(numpy.ceil(screen.max(0)).astype(int) + 1, image.shape[0])
    if (hi <= lo).any():
        return
    a, b, c = screen
    area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
    if abs(area) < 1e-9:
        return
    x, y = numpy.meshgrid(numpy.arange(lo[0], hi[0]) + 0.5, numpy.arange(lo[1], hi[1]) + 0.5)
    w1 = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / area
    w2 = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / area
    w0 = 1 - w1 - w2
    inside = (w0 >= -1e-6) & (w1 >= -1e-6) & (w2 >= -1e-6)
    near = w0 * z[0] + w1 * z[1] + w2 * z[2]
    window = (slice(lo[1], hi[1]), slice(lo[0], hi[0]))
    inside &= near < depth[window]
    if not inside.any():
        return
    at = w0[inside, None] * uv[0] + w1[inside, None] * uv[1] + w2[inside, None] * uv[2]
    height, width = pixels.shape[:2]
    colour = pixels[numpy.clip(at[:, 1].astype(int), 0, height - 1), numpy.clip(at[:, 0].astype(int), 0, width - 1)]
    solid = colour[:, 3] > 25
    rows, cols = numpy.nonzero(inside)
    rows, cols = rows[solid] + lo[1], cols[solid] + lo[0]
    image[rows, cols, :3] = (colour[solid, :3] * shade).astype(numpy.uint8)
    image[rows, cols, 3] = 255
    depth[rows, cols] = near[inside][solid]


def render(model, size=192):
    """画成 `size` 见方的透明底图片；模型里没有面就把第一张贴图放进去。"""
    library = pictures(model)
    found = list(faces(model))
    if not found:
        blank = Image.new("RGBA", (size, size))
        if library:
            first = Image.fromarray(next(iter(library.values()))[0])
            scale = size / max(first.size)
            first = first.resize((max(1, int(first.width * scale)), max(1, int(first.height * scale))), Image.NEAREST)
            blank.paste(first, ((size - first.width) // 2, (size - first.height) // 2))
        return blank
    every = numpy.concatenate([points for points, _, _ in found])
    xs, ys = every @ RIGHT, -(every @ UP)
    big = size * 2
    scale = big * 0.94 / max(numpy.ptp(xs), numpy.ptp(ys), 1e-6)
    shift = numpy.array((big / 2 - (xs.min() + xs.max()) / 2 * scale, big / 2 - (ys.min() + ys.max()) / 2 * scale))
    image = numpy.zeros((big, big, 4), numpy.uint8)
    depth = numpy.full((big, big), numpy.inf)
    for points, uv, texture in found:
        pixels, uv_size = library.get(texture, (PLAIN, (16, 16)))
        normal = numpy.cross(points[1] - points[0], points[2] - points[0])
        length = numpy.linalg.norm(normal)
        if length < 1e-9:
            continue
        normal = normal / length
        if normal @ INTO > 0:
            normal = -normal  # 网格面的绕向不一定一致，朝镜头的一侧算光
        shade = 0.55 + 0.45 * max(float(normal @ LIGHT), 0.0)
        screen = numpy.stack((points @ RIGHT, -(points @ UP)), 1) * scale + shift
        z = points @ INTO
        texel = numpy.array(uv, float) / uv_size * (pixels.shape[1], pixels.shape[0])
        for k in range(1, len(points) - 1):
            pick = [0, k, k + 1]
            raster(image, depth, screen[pick], z[pick], texel[pick], pixels, shade)
    return Image.fromarray(image).resize((size, size), Image.LANCZOS)
