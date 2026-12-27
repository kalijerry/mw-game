"""Item icons drawn from a machine's own rig, so that each one reads as itself.

A topic file asks for them with `ICONS = True`. The icon shows the parts that stand
still while the machine is idle, seen from the same corner as other block icons."""
from pack_iso_parts import iso_parts
from pack_rig_tiles import tiles
from pack_rig_topics import topics


def _idle(rig):
    for group in rig["groups"]:
        if "idle" in group.get("when", ["idle"]):
            yield from group["solids"]


def _spans(solid):
    """The boxes of one solid; a drum becomes two crossed boxes, close to round at icon size."""
    if "box" in solid:
        yield solid["box"][:3], solid["box"][3:]
        return
    drum = solid["drum"]
    axis = "xyz".index(drum["axis"])
    across = [i for i in range(3) if i != axis]
    for wide in (0, 1):
        lo, hi = [0.0] * 3, [0.0] * 3
        lo[axis], hi[axis] = drum["span"]
        for n, i in enumerate(across):
            r = drum["radius"] * (1.0 if n == wide else 0.6)
            lo[i], hi[i] = drum["at"][i] - r, drum["at"][i] + r
        yield lo, hi


def rig_icon(rig, textures, size):
    """One icon `size` pixels wide; a rig of several blocks is shrunk to fit."""
    scale = 1 / max(rig["size"])
    boxes = []
    for solid in _idle(rig):
        tex = solid["tex"]
        side = tex.get("all")
        faces = {"up": tex.get("cap", side), "front": side, "west": side}
        for lo, hi in _spans(solid):
            boxes.append({"from": [v * scale for v in lo], "to": [v * scale for v in hi], "faces": faces})
    return iso_parts(boxes, textures.get, size)


def rig_icons(skip, size):
    """Icons by block name for every topic that asks; hand-drawn ones in `skip` stay."""
    textures, out = tiles(size), {}
    for module in topics().values():
        if getattr(module, "ICONS", False):
            for block, name in module.BLOCKS.items():
                if block not in skip:
                    out[block] = rig_icon(module.RIGS[name](), textures, size)
    return out
