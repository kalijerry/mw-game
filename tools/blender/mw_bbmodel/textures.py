"""贴图 ⇄ 材质。"""
import base64
import hashlib
import struct
import tempfile
import zlib
from array import array
from pathlib import Path

import bpy

from .common import bare, stem


def pixels(image):
    width, height = image.size
    data = array("f", [0.0]) * (width * height * 4)
    image.pixels.foreach_get(data)
    return width, height, bytes(min(255, max(0, int(v * 255 + .5))) for v in data)


def digest(image):
    width, height, raw = pixels(image)
    return f"{width}x{height}:{hashlib.sha1(raw).hexdigest()}"


def png(image):
    """自己写 PNG：像素原样进出，不过色彩管理。Blender 的行是从下往上的。"""
    width, height, raw = pixels(image)
    rows = b"".join(b"\0" + raw[y * width * 4:(y + 1) * width * 4] for y in range(height - 1, -1, -1))

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    out = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")
    return "data:image/png;base64," + base64.b64encode(out).decode()


def picture(name, source):
    """`data:` 地址 → 打包进 .blend 的图片。"""
    if not source.startswith("data:image/png;base64,"):
        return None
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "texture.png"
        path.write_bytes(base64.b64decode(source.split(",", 1)[1]))
        image = bpy.data.images.load(str(path))
        image.pack()
    image.name = name
    image.filepath_raw = ""
    return image


def image_node(material):
    if not material or not material.use_nodes:
        return None
    found = [n for n in material.node_tree.nodes if n.type == "TEX_IMAGE" and n.image]
    return next((n for n in found if n.outputs["Color"].is_linked), found[0] if found else None)


def material(name, index, source):
    out = bpy.data.materials.new(name)
    out.use_nodes = True
    out["mw_tex"] = index
    out["mw_name"] = out.name
    image = picture(name, source) if index >= 0 else None
    if image:
        tree = out.node_tree
        node = tree.nodes.new("ShaderNodeTexImage")
        node.image, node.interpolation = image, "Closest"
        shader = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
        tree.links.new(node.outputs["Color"], shader.inputs["Base Color"])
        tree.links.new(node.outputs["Alpha"], shader.inputs["Alpha"])
        out["mw_image"] = image.name
        out["mw_sum"] = digest(image)
    return out


class Table:
    """导出时的贴图表：原有的照原顺序留着，改过的换图，新材质接在后面。"""

    def __init__(self, doc, fresh_id, notes):
        self.items = [dict(t) for t in doc.get("textures", [])]
        self.resolution = doc.get("resolution") or {"width": 16, "height": 16}
        self.suffix = not self.items or any(t["name"].endswith(".png") for t in self.items)
        self.fresh_id, self.notes, self.seen = fresh_id, notes, {}

    def size(self, index):
        item = self.items[index] if index is not None else {}
        return (item.get("uv_width") or self.resolution["width"], item.get("uv_height") or self.resolution["height"])

    def index(self, mat):
        if mat is None or mat.get("mw_tex") == -1:
            return None
        if mat not in self.seen:
            self.seen[mat] = self.place(mat)
        return self.seen[mat]

    def place(self, mat):
        node = image_node(mat)
        image = node.image if node else None
        old = mat.get("mw_tex")
        renamed = bare(mat.name) != bare(mat.get("mw_name", ""))
        swapped = image is not None and bare(image.name) != bare(mat.get("mw_image", ""))
        if old is not None and old < len(self.items):
            item = self.items[old]
            name = stem(item["name"])
            if renamed:
                name = stem(bare(mat.name))
            elif swapped:
                name = stem(bare(image.name))
            changed = image is not None and digest(image) != mat.get("mw_sum")
            if name == stem(item["name"]) and not swapped:
                if changed:
                    self.redraw(item, image)
                return old
        else:
            name = bare(mat.name)
            if image is not None and name.startswith(("Material", "材质")):
                name = bare(image.name)
            name = stem(name)
        full = name + (".png" if self.suffix else "")
        item = {"uuid": self.fresh_id(), "id": str(len(self.items)), "name": full, "width": 16, "height": 16,
                "uv_width": self.resolution["width"], "uv_height": self.resolution["height"], "source": ""}
        if image is None:
            self.notes.append(f"材质“{mat.name}”没有贴图，导出的是空贴图（只有现成的材质名能直接用）")
        else:
            self.redraw(item, image)
        for i, other in enumerate(self.items):
            if other["name"] == item["name"] and other.get("source") == item["source"]:
                return i
        self.items.append(item)
        return len(self.items) - 1

    def redraw(self, item, image):
        width, height = image.size
        item.update(width=width, height=height, source=png(image))
        item["uv_height"] = item.get("uv_width", 16) * height // width
