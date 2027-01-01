"""HK 西洋菜南街的沿街灯箱、金属檐板与商铺玻璃。"""

from math import atan2, ceil, degrees, floor, hypot

from ..furniture import _protected

NAME = "旺角西洋菜南街"
CENTER = (22.31735, 114.17043)

_WALK = {"walk", "plaza", "crossing"}
_STREET = _WALK | {"road"}
_FACADE = {"brick", "concrete", "gray", "white", "black", "red", "blue", "yellow", "metal", "glass"}
_BOX = ("blue", "red", "purple", "green", "orange")


def _spine(roads):
    """按登打士街至亚皆老街之间的源车道匹配沿街铺面。"""
    samples = {}
    for road in roads:
        if road["kind"] != "road" or road.get("bridge"):
            continue
        for (ax, az), (bx, bz) in zip(road["line"], road["line"][1:]):
            if abs(bz - az) < max(3, 2 * abs(bx - ax)):
                continue
            for z in range(max(-185, ceil(min(az, bz))), min(188, floor(max(az, bz))) + 1):
                x = ax + (bx - ax) * (z - az) / (bz - az)
                error = abs(x - (0.20 * z - 4))
                if error <= 14:
                    samples[z] = min(samples.get(z, (15, 0)), (error, round(x)))
    if len(samples) < 30:
        raise ValueError("西洋菜南街缺可核对的沿街车道")
    return {z: rank[1] for z, rank in sorted(samples.items())}


def _air(world, x, y, z, count):
    return all(world.get(x, y + i, z) == "air" for i in range(count))


def _storefronts(world, spine, protected):
    rows = {}
    for z, axis in spine.items():
        for side in (-1, 1):
            for distance in range(3, 17):
                x = axis + distance * side
                verge = x - side, z
                if (x, z) in world.roads or (x, z) in protected or verge in protected:
                    continue
                if world.roads.get(verge) not in _WALK:
                    continue
                y = world.ground(*verge)
                if all(world.get(x, y + i, z) in _FACADE for i in (2, 4)) and _air(world, verge[0], y + 1, z, 3):
                    rows[side, z] = x, y
                    break
    return rows


def _hang_boards(world, facing, protected):
    boxes = awnings = display = 0
    lights = []
    for (side, z), (x, y) in sorted(facing.items()):
        if all(abs(facing.get((side, z + d), (x + 3, y))[0] - x) > 1 for d in (-1, 1)):
            continue
        verge = x - side
        if _air(world, verge, y + 4, z, 1):
            world.paint(verge, z, y + 4, y + 4, "gray" if z % 4 else "metal")
            awnings += 1
        if world.get(x, y + 3, z) in _FACADE - {"glass"} and z % 6 in (0, 1, 2, 3):
            world.paint(x, z, y + 3, y + 3, "metal")
            display += 1
        if world.get(x, y + 1, z) == "glass" and z % 5 in (0, 1):
            world.paint(x, z, y + 1, y + 1, "gray")
        if z % 7 not in (1, 2) or not _air(world, verge, y + 5, z, 4):
            continue
        if not any(world.get(x, y + k, z) in _FACADE for k in (5, 6, 7)):
            continue
        color = _BOX[(z // 7 - side) % len(_BOX)]
        world.paint(verge, z, y + 5, y + 5, "white")
        world.paint(verge, z, y + 6, y + 7, color)
        world.paint(verge, z, y + 8, y + 8, "white")
        roadward = verge - side
        if (roadward, z) not in protected and world.roads.get((roadward, z)) in _WALK and _air(world, roadward, y + 6, z, 1):
            world.paint(roadward, z, y + 6, y + 6, "light")
            lights.append((roadward, y + 6, z))
        else:
            world.paint(verge, z, y + 6, y + 6, "light")
            lights.append((verge, y + 6, z))
        boxes += 1
    if not boxes or not awnings:
        raise ValueError("西洋菜南街缺可用灯箱立面")
    return lights, {"sign_boxes": boxes, "awning_cells": awnings, "storefront_trim": display}


def _visible(world, eye, voxel):
    center = tuple(a + 0.5 for a in voxel)
    steps = ceil(hypot(*(b - a for a, b in zip(eye, center))) * 3) or 1
    for step in range(1, steps + 1):
        cell = tuple(floor(a + (b - a) * step / steps) for a, b in zip(eye, center))
        if world.get(*cell) != "air":
            return cell == voxel
    return False


def _pose(eye, target, pitch):
    yaw = degrees(atan2(target[0] + 0.5 - eye[0], eye[2] - target[2] - 0.5))
    return *eye, round(yaw, 1), pitch


def _views(world, lights):
    focus = min(lights, key=lambda p: (abs(p[2] - 20), p))
    neighbours = [p for p in lights if hypot(p[0] - focus[0], p[2] - focus[2]) < 26]
    candidates = []
    for (x, z), kind in sorted(world.roads.items()):
        distance = hypot(x - focus[0], z - focus[2])
        if kind not in _STREET or not 8 <= distance <= 26:
            continue
        ground = world.ground(x, z)
        eye = x + 0.5, ground + 2.6, z + 0.5
        if _air(world, x, ground + 1, z, 2) and _visible(world, eye, focus):
            visible = sum(_visible(world, eye, p) for p in neighbours)
            candidates.append((visible, kind in _WALK, z, x, eye))
    if not candidates:
        raise ValueError("西洋菜南街无可见灯箱的地面机位")
    night = max(candidates)[-1]
    street = min(candidates, key=lambda item: (item[2], -item[0], -item[1], item[3]))[-1]
    elevated = []
    for dx, dz in ((12, -34), (-12, -34), (12, 34), (-12, 34), (27, -22), (-27, 22), (27, 22), (-27, -22)):
        x, z = focus[0] + dx, focus[2] + dz
        for rise in (25, 31, 37, 43):
            y = focus[1] + rise
            eye = x + 0.5, y + 0.5, z + 0.5
            if (x, z) in world.surface and _air(world, x, y - 2, z, 5) and _visible(world, eye, focus):
                count = sum(_visible(world, eye, lum) for lum in neighbours)
                elevated.append((count, -rise, eye))
    if not elevated:
        raise ValueError("西洋菜南街无无遮挡的低空机位")
    eye = max(elevated)[-1]
    pitch = -degrees(atan2(eye[1] - focus[1] - 0.5, hypot(eye[0] - focus[0], eye[2] - focus[2])))
    return {"street": _pose(street, focus, 8), "night": _pose(night, focus, 14),
            "above": _pose(eye, focus, round(pitch, 1))}


def polish(world, doors, data):
    """在车道外给已落在真实临街面的商铺装配抽象灯箱与檐板。"""
    spine = _spine(data["roads"])
    protected = _protected(doors)
    lights, report = _hang_boards(world, _storefronts(world, spine, protected), protected)
    return {**_views(world, lights), "report": report}
