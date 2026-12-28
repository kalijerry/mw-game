"""`.bbmodel` → Blender 场景。"""
import json
from pathlib import Path

import bpy
from mathutils import Matrix

from . import motion, textures
from .common import FPS, MERGE_OVER, UNIT, marks, plain, stem
from .parts import faces_of
from .rebuild import weld
from .space import scene_angles, to_scene


class Mesh:
    """攒一个物体要用的点、面、UV 和材质。"""

    def __init__(self):
        self.points, self.faces, self.uvs, self.slots, self.parts, self.materials = [], [], [], [], [], []

    def add(self, faces, part, material_of, size_of):
        points, loops = weld(faces)
        if any(len(set(loop)) != len(loop) for loop in loops):  # 纸片：面各用各的点
            points = [p for f in faces for p in f["points"]]
            starts = iter(range(len(points)))
            loops = [[next(starts) for _ in f["points"]] for f in faces]
        base = len(self.points)
        self.points += [to_scene(p) for p in points]
        for face, loop in zip(faces, loops):
            material = material_of(face["texture"])
            if material not in self.materials:
                self.materials.append(material)
            width, height = size_of(face["texture"])
            self.faces.append([base + i for i in loop])
            self.uvs += [(u / width, 1 - v / height) for u, v in face["uvs"]]
            self.slots.append(self.materials.index(material))
            self.parts.append(part)

    def build(self, name):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(self.points, [], self.faces)
        for material in self.materials:
            mesh.materials.append(material)
        mesh.polygons.foreach_set("material_index", self.slots)
        layer = mesh.uv_layers.new(name="UVMap")
        layer.uv.foreach_set("vector", [c for uv in self.uvs for c in uv])
        mesh.attributes.new(UNIT, "INT", "FACE").data.foreach_set("value", self.parts)
        mesh.update()
        return bpy.data.objects.new(name, mesh)


def load(path, merge=None):
    path = Path(path)
    doc = json.loads(path.read_text("utf-8"))
    if float(doc.get("meta", {}).get("format_version", "0")) < 5:
        raise ValueError("工程文件格式太旧，请用 5.0 以上的版本打开后另存一次")
    scene = bpy.context.scene
    collection = bpy.data.collections.new(path.stem)
    scene.collection.children.link(collection)
    collection["mw_doc"] = json.dumps(doc, ensure_ascii=False)
    collection["mw_path"] = str(path.resolve())
    merge = len(doc.get("elements", [])) > MERGE_OVER if merge is None else merge

    listed = doc.get("textures", [])
    mats = {}

    def material_of(index):
        index = -1 if index is None else index
        if index not in mats:
            item = listed[index] if index >= 0 else {"name": "无贴图"}
            mats[index] = textures.material(stem(item["name"]), index, item.get("source") or "")
        return mats[index]

    for i in range(len(listed)):
        material_of(i)

    resolution = doc.get("resolution") or {"width": 16, "height": 16}

    def size_of(index):
        item = listed[index] if index is not None else {}
        return item.get("uv_width") or resolution["width"], item.get("uv_height") or resolution["height"]

    index_of = {e["uuid"]: i for i, e in enumerate(doc.get("elements", []))}
    elements = doc.get("elements", [])
    groups = {g["uuid"]: g for g in doc.get("groups", [])}
    bones = {}

    def attach(child, parent):
        """`parent` 是 (空物体, 它的支点)。部件顶点就是模型坐标，支点在父级逆矩阵里抵掉。"""
        collection.objects.link(child)
        if parent:
            child.parent = parent[0]
            if child.type == "MESH":
                child.matrix_parent_inverse = Matrix.Translation([-c for c in parent[1]])

    def walk(nodes, parent, label):
        merged = {}
        for node in nodes:
            if isinstance(node, str):
                index = index_of.get(node)
                if index is None:
                    continue
                element = elements[index]
                faces = faces_of(element)
                if not faces:
                    continue
                name = element.get("name") or "part"
                hidden = element.get("visibility") is False
                key = (" ".join(marks(name)), hidden) if merge else (index, hidden)
                if key not in merged:
                    title = " ".join([label, *marks(name)]) if merge else name
                    merged[key] = (Mesh(), title, hidden)
                merged[key][0].add(faces, index + 1, material_of, size_of)
                continue
            group = {**node, **groups.get(node["uuid"], {})}
            empty = bpy.data.objects.new(group.get("name") or "group", None)
            empty.empty_display_type, empty.empty_display_size = "PLAIN_AXES", .25
            empty.rotation_mode = "XZY"
            attach(empty, parent)
            origin = to_scene(group.get("origin") or (0, 0, 0))
            empty.location = [o - p for o, p in zip(origin, parent[1])] if parent else origin
            empty.rotation_euler = scene_angles(group.get("rotation") or (0, 0, 0))
            empty["mw_group"], empty["mw_bname"] = node["uuid"], empty.name
            bones[node["uuid"]] = empty
            walk(node.get("children", []), (empty, origin), plain(group.get("name")) or "group")
        for mesh, title, hidden in merged.values():
            obj = mesh.build(title)
            obj["mw_name"], obj["mw_marks"] = obj.name, " ".join(marks(title))
            attach(obj, parent)
            if hidden:
                obj.hide_set(True)

    walk(doc.get("outliner", []), None, "零件")

    scene.render.fps = FPS
    animations = doc.get("animations", [])
    for animation in animations:
        for bone, animator in animation.get("animators", {}).items():
            if bone in bones and "mw_anim" not in bones[bone]:
                motion.load(bones[bone], animation, animator)
    if animations:
        scene.frame_start = 0
        scene.frame_end = round(max(a["length"] for a in animations) * FPS)
    scene.frame_set(0)
    layer = bpy.context.view_layer.layer_collection.children.get(collection.name)
    if layer:  # 之后新建的东西落在这个集合里
        bpy.context.view_layer.active_layer_collection = layer
    return collection
