"""机器造型 → 建模软件工程文件（`.bbmodel`，通用模型 5.0）。贴图图片由调用者给。"""
import uuid

from rig_model_prism import mesh

FACES = ("north", "south", "east", "west", "up", "down")


def of_face(tex, face):
    """游戏挑贴图的次序：这一面、`side`、`all`。"""
    side = tex.get("side") if face not in ("up", "down") else None
    return tex.get(face) or side or tex.get("all")


class Project:
    def __init__(self, name, images):
        self.name, self.images = name, images
        self.textures, self.elements, self.groups, self.animations = [], [], [], {}
        self.count = 0

    def uid(self):
        """固定的编号：同一份造型每次导出一样。"""
        self.count += 1
        return str(uuid.uuid5(uuid.NAMESPACE_OID, f"{self.name}/{self.count}"))

    def texture(self, name):
        if name is None:
            return None
        if name not in self.textures:
            self.textures.append(name)
        return self.textures.index(name)

    def element(self, solid):
        turn = solid.get("turn")
        turned = [turn["deg"] if turn and turn["axis"] == a else 0 for a in "xyz"]
        marks = ("[glow]" if solid.get("glow") else "", f"[{solid['use']}]" if "use" in solid else "")
        tex, uid = solid["tex"], self.uid()
        out = {"uuid": uid, "rotation": turned}
        if "box" in solid:
            b = solid["box"]
            faces = {f: {"uv": [0, 0, 16, 16], "texture": self.texture(of_face(tex, f))} for f in FACES}
            for f in solid.get("hide", ()):  # covered by other parts: the editor need not draw it
                faces[f]["texture"] = None
            out.update(type="cube", box_uv=False, origin=turn["pivot"] if turn else [(b[k] + b[k + 3]) / 2 for k in range(3)],
                       faces=faces, **{"from": b[:3], "to": b[3:]})
            name = "box"
        else:
            drum = solid["drum"]
            centre = list(drum["at"])
            centre["xyz".index(drum["axis"])] = sum(drum["span"]) / 2
            origin = turn["pivot"] if turn else centre
            points, faces = mesh(drum, self.texture(tex.get("all")), self.texture(tex.get("cap", tex.get("all"))), origin)
            out.update(type="mesh", origin=origin, vertices=points, faces=faces)
            name = "drum_" + drum["axis"]
        out["name"] = " ".join(part for part in (name, *marks) if part)
        self.elements.append(out)
        return uid

    def keyframes(self, group, period, channel, frames, smooth):
        animation = self.animations.setdefault(period, {
            "uuid": self.uid(), "name": f"cycle_{period:.4g}s", "loop": "loop", "length": period, "snapping": 100, "animators": {}})
        animator = animation["animators"].setdefault(group, {"name": group[:8], "type": "bone", "keyframes": []})
        for time, (x, y, z) in frames:
            animator["keyframes"].append({"channel": channel, "time": time, "uuid": self.uid(),
                                          "interpolation": "catmullrom" if smooth else "linear",
                                          "data_points": [{"x": x, "y": y, "z": z}]})

    def bone(self, name, op, children):
        """套一层组带一个动作。"""
        uid, kind = self.uid(), next(iter(op), None)
        body = op.get(kind, {})
        curve = body.get("curve", {})
        if curve.get("phase"):
            name += f" [phase {curve['phase']!r}]"
        self.groups.append({"uuid": uid, "name": name, "origin": body.get("pivot", [0, 0, 0]), "rotation": [0, 0, 0]})
        only = lambda axis, v: [v if a == axis else 0 for a in "xyz"]
        if kind == "spin":
            start, period = body.get("phase", 0), body["period"]
            end = start + (360 if period > 0 else -360)
            frames = [(0, only(body["axis"], start)), (abs(period), only(body["axis"], end))]
            self.keyframes(uid, abs(period), "rotation", frames, False)
        elif kind:
            if kind == "swing":
                channel, value = "rotation", lambda v: only(body["axis"], v)
            elif kind == "slide":
                channel, value = "position", lambda v: [v * c for c in body["dir"]]
            else:
                channel, value = "scale", lambda v: [v, v, v]
            frames = [(t, value(v)) for t, v in curve["keys"]]
            self.keyframes(uid, curve["period"], channel, frames, curve.get("ease", False))
        return {"uuid": uid, "isOpen": False, "children": children}


def project(name, rig):
    """一台造型的工程文件内容；`images(贴图名)` 在 [`embed`] 里给。"""
    p = Project(name, None)
    outliner, folders = [], {}
    for n, group in enumerate(rig["groups"]):
        children = [p.element(s) for s in group["solids"]]
        if path := group.get("name"):  # a still group under named folders, `a/b/c`
            inside, key = outliner, ()
            for part in path.split("/"):
                key += (part,)
                if key not in folders:
                    folders[key] = p.bone(part, {}, [])
                    inside.append(folders[key])
                inside = folders[key]["children"]
            inside += children
            continue
        ops = group.get("ops") or [{}]
        label = f"part{n}" if group.get("ops") else f"body{n}"
        for level, op in enumerate(ops):
            if level == len(ops) - 1:  # 状态标记写在最外层
                marks = [*group.get("when", []), *(["always"] if group.get("always") else [])]
                suffix = "".join(f" [{m}]" for m in marks)
            else:
                suffix = ""
            node = p.bone(label + suffix, op, children)
            children = [node]
        outliner += children
    return p, {
        "meta": {"format_version": "5.0", "model_format": "free", "box_uv": False},
        "name": name, "resolution": {"width": 16, "height": 16},
        "elements": p.elements, "groups": p.groups, "outliner": outliner,
        "animations": list(p.animations.values()),
    }


def embed(name, rig, images):
    """工程文件，`images` 是贴图名到 `data:` 地址。"""
    p, model = project(name, rig)
    model["textures"] = [{"uuid": p.uid(), "id": str(i), "name": t + ".png", "width": 16, "height": 16,
                          "uv_width": 16, "uv_height": 16, "source": images.get(t, "")}
                         for i, t in enumerate(p.textures)]
    return model
