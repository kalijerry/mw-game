"""Blender 场景 → `.bbmodel`。原件里认识、又没改过的部分原样写回。"""
import json
import uuid
from pathlib import Path

import bpy
from mathutils import Euler, Matrix

from . import checks, motion, textures
from .common import UNIT, bare, marks, plain
from .parts import faces_of, same
from .rebuild import element_of
from .space import scene_angles, to_model, tidy3

SHAPES = {"MESH", "CURVE", "FONT", "SURFACE", "META"}
UNREADABLE = {"ARMATURE": "骨骼", "LATTICE": "晶格", "GPENCIL": "蜡笔", "GREASEPENCIL": "蜡笔", "VOLUME": "体积", "POINTCLOUD": "点云"}


def fresh_id():
    return str(uuid.uuid4())


def chosen():
    """要导出哪个导入过的集合（没有就整个场景）。"""
    imported = [c for c in bpy.context.scene.collection.children_recursive if "mw_doc" in c]
    if not imported:
        return None, imported
    active = bpy.context.view_layer.objects.active
    for c in imported:
        if active and active.name in c.all_objects:
            return c, imported
    if len(imported) == 1:
        return imported[0], imported
    raise ValueError("场景里导入了好几个模型，请先点选要导出的那个模型里的任意一个物体")


class Scene:
    def __init__(self, doc):
        self.doc = doc
        self.originals = {g["uuid"]: g for g in doc.get("groups", [])}
        self.cache = {}

    def turn_of(self, empty):
        group = self.originals.get(empty.get("mw_group"), {})
        return Euler(scene_angles(group.get("rotation") or (0, 0, 0)), "XZY").to_matrix().to_4x4()

    def basis(self, obj):
        rest = obj.get("mw_rest")
        if not rest:
            return obj.matrix_basis
        return Matrix.LocRotScale(rest[0:3], Euler(rest[3:6], obj.rotation_mode), rest[6:9])

    def local(self, obj):
        return (obj.matrix_parent_inverse @ self.basis(obj)) if obj.parent else self.basis(obj)

    def space(self, obj):
        """物体自己的坐标 → 原件坐标（还没换单位）。组原有的角度不算进去，新加的旋转缩放算。"""
        if obj is None:
            return Matrix.Identity(4)
        if obj not in self.cache:
            out = self.space(obj.parent) @ self.local(obj)
            if obj.type == "EMPTY":
                out = out @ self.turn_of(obj).inverted()
            self.cache[obj] = out
        return self.cache[obj]

    def pivot(self, empty):
        return tidy3(to_model((self.space(empty.parent) @ self.local(empty)).translation))


def holder(obj, bones):
    node = obj.parent
    while node is not None:
        if node in bones:
            return bones[node]
        node = node.parent
    return None


def faces_in(obj, scene, table, depsgraph):
    """物体（带修改器）的面，按原件编号分好；坐标和 UV 已是原件的。"""
    shown = obj.evaluated_get(depsgraph)
    mesh = shown.to_mesh()
    if mesh is None:
        return []
    matrix = scene.space(obj)
    flipped = matrix.determinant() < 0
    points = [to_model(matrix @ v.co) for v in mesh.vertices]
    layer = mesh.uv_layers.active
    uvs = [0.0] * (len(mesh.loops) * 2)
    if layer:
        layer.uv.foreach_get("vector", uvs)
    part = mesh.attributes.get(UNIT)
    out = []
    for n, face in enumerate(mesh.polygons):
        slot = shown.material_slots[face.material_index].material if face.material_index < len(shown.material_slots) else None
        index = table.index(slot.original if slot else None)
        width, height = table.size(index)
        loops = list(face.loop_indices)
        if flipped:
            loops.reverse()
        out.append((list(face.vertices), part.data[n].value if part else 0, {
            "points": [points[mesh.loops[i].vertex_index] for i in loops],
            "uvs": [(uvs[2 * i] * width, (1 - uvs[2 * i + 1]) * height) for i in loops],
            "texture": index}))
    shown.to_mesh_clear()
    return out


def islands(faces):
    """连在一起的面算一个零件。"""
    root = {}

    def find(v):
        while root.setdefault(v, v) != v:
            root[v] = root[root[v]]
            v = root[v]
        return v

    for vertices, _, _ in faces:
        for v in vertices[1:]:
            root[find(v)] = find(vertices[0])
    out = {}
    for item in faces:
        out.setdefault(find(item[0][0]), []).append(item)
    return list(out.values())


def title(obj, old):
    """元素名：改了物体名字里的标记就跟着换。"""
    now = marks(obj.name)
    if old is None:
        return bare(obj.name)
    name = old.get("name") or ""
    if " ".join(now) != obj.get("mw_marks", " ".join(now)):
        name = " ".join([plain(name), *now]).strip()
    return name


def elements_of(obj, faces, elements, taken, notes):
    """一个物体里的元素：[(原编号, 元素)]。"""
    by_part = {}
    for item in faces:
        by_part.setdefault(item[1], []).append(item)
    pieces = []
    for part, mine in by_part.items():
        old = elements[part - 1] if 0 < part <= len(elements) else None
        if old is not None and part not in taken and same([f for _, _, f in mine], faces_of(old)):
            taken.add(part)
            name = title(obj, old)
            yield part, old if name == (old.get("name") or "") else {**old, "name": name}
        else:
            pieces += [(part, piece) for piece in islands(mine)]
    for part, piece in pieces:
        old = elements[part - 1] if 0 < part <= len(elements) else None
        first = old is not None and part not in taken
        shapes = [f for _, _, f in piece]
        if first:
            taken.add(part)
            if same(shapes, faces_of(old)):
                name = title(obj, old)
                yield part, old if name == (old.get("name") or "") else {**old, "name": name}
                continue
        name = title(obj, old)
        element, note = element_of(shapes, old, name, old["uuid"] if first else fresh_id())
        if note:
            notes.append(f"{name}：{note}")
        yield part if first else None, element


def save(path):
    """写出 `path`，返回给画师看的提示。"""
    path, notes = Path(path), []
    if bpy.context.object and bpy.context.object.mode != "OBJECT":
        bpy.ops.object.mode_set(mode="OBJECT")
    collection, imported = chosen()
    others = {o for c in imported if c != collection for o in c.all_objects}
    objects = [o for o in bpy.context.scene.objects if o not in others]
    doc = json.loads(collection["mw_doc"]) if collection else {
        "meta": {"format_version": "5.0", "model_format": "free", "box_uv": False},
        "name": path.stem, "resolution": {"width": 16, "height": 16}}
    scene = Scene(doc)
    table = textures.Table(doc, fresh_id, notes)
    depsgraph = bpy.context.evaluated_depsgraph_get()

    empties = [o for o in objects if o.type == "EMPTY" and o.empty_display_type != "IMAGE" and not o.instance_collection]
    bones = {}
    for empty in sorted(empties, key=lambda o: o.name != o.get("mw_bname")):
        ident = empty.get("mw_group")
        bones[empty] = ident if ident and ident not in bones.values() else fresh_id()

    elements = doc.get("elements", [])
    taken, found = set(), []
    for obj in sorted(objects, key=lambda o: o.name):
        if obj.type in UNREADABLE:
            notes.append(f"“{obj.name}”是{UNREADABLE[obj.type]}，游戏读不了，没有导出。动作请加在空物体上")
        if obj.instance_collection:
            notes.append(f"“{obj.name}”是集合实例，没有导出，请先“使实例独立存在”")
        if obj.type not in SHAPES:
            continue
        if obj.animation_data and obj.animation_data.action:
            notes.append(f"“{obj.name}”上的动画没有导出：动画要加在装着它的空物体上")
        for part, element in elements_of(obj, faces_in(obj, scene, table, depsgraph), elements, taken, notes):
            found.append((part, element, holder(obj, bones)))
    index_of = {e["uuid"]: i + 1 for i, e in enumerate(elements)}
    old_home, order = {}, {}

    def walk(nodes, home):
        for n, node in enumerate(nodes):
            ident = node if isinstance(node, str) else node["uuid"]
            old_home[ident], order[ident] = home, n
            if not isinstance(node, str):
                walk(node.get("children", []), ident)

    walk(doc.get("outliner", []), None)
    alive = set(bones.values())
    for element in elements:  # 定位点之类没有面，Blender 里不显示，照原样带回
        if faces_of(element) is None and (old_home.get(element["uuid"]) in alive | {None}):
            found.append((index_of[element["uuid"]], element, old_home.get(element["uuid"])))
    found.sort(key=lambda f: (f[0] is None, f[0] or 0))

    children = {}
    for _, element, home in found:
        children.setdefault(home, []).append(element["uuid"])
    old_nodes, groups = {}, {}

    def collect(nodes):
        for node in nodes:
            if isinstance(node, dict):
                old_nodes[node["uuid"]] = node
                collect(node.get("children", []))

    collect(doc.get("outliner", []))
    for empty, ident in bones.items():
        old = scene.originals.get(ident)
        name = (old or old_nodes.get(ident, {})).get("name")
        if name is None or bare(empty.name) != bare(empty.get("mw_bname", "")):
            name = bare(empty.name)
        origin = scene.pivot(empty)
        if old and all(abs(a - b) < 1e-3 for a, b in zip(origin, old.get("origin") or (0, 0, 0))):
            origin = old.get("origin", origin)  # 只差单精度误差
        entry = {**(old or {}), "uuid": ident, "name": name, "origin": origin}
        if old is None:
            entry["rotation"] = [0, 0, 0]
        groups[ident] = entry
        children.setdefault(holder(empty, bones), []).append(ident)

    def tree(home):
        out = []
        for ident in sorted(children.get(home, []), key=lambda i: order.get(i, len(order))):
            if ident not in groups:
                out.append(ident)
                continue
            node = {k: v for k, v in old_nodes.get(ident, {"isOpen": False}).items() if k not in ("name", "origin", "rotation")}
            out.append({**node, "uuid": ident, "children": tree(ident)})
        return out

    rank = {g: i for i, g in enumerate(scene.originals)}
    out = {**doc, "elements": [e for _, e, _ in found], "outliner": tree(None),
           "groups": sorted(groups.values(), key=lambda g: rank.get(g["uuid"], len(rank))), "textures": table.items}
    animations = motion.save(doc, {ident: empty for empty, ident in bones.items()})
    if animations or "animations" in doc:
        out["animations"] = animations
    notes += checks.game(out, path)
    path.write_text(json.dumps(out, ensure_ascii=False, separators=(",", ":")) + "\n", "utf-8")
    return notes
