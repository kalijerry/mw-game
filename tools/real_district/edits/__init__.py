"""Compare saved block snapshots and replay explicit, versioned voxel edits."""

from ..build.world import HEIGHT

AIR = "air"
SCHEMA = 1


def _contains(bounds, cell):
    return all(bounds[i] <= cell[i] <= bounds[i + 3] for i in range(3))


def _record(cell, before, after, object_id):
    operation = "remove" if after == AIR else "add" if before == AIR else "replace"
    return dict(cell=list(cell), before=before, after=after, operation=operation, object=object_id)


def _patch(version, objects, changes, conflicts=()):
    return dict(schema=SCHEMA, base_version=version, objects=list(objects),
                changes=list(changes), conflicts=list(conflicts))


def _object_at(objects, cell):
    matches = [obj["id"] for obj in objects if _contains(obj["bounds"], cell)]
    if len(matches) > 1:
        raise ValueError(f"overlapping object bounds at {cell}: {matches}")
    return matches[0] if matches else None


def diff(base_version, old, manual, objects=(), bounds=None):
    """Compare two complete snapshots of a saved work area; absent cells are air.

    Each snapshot is a dict from (x, y, z) to material. Clip to inclusive
    bounds when the exporter includes unrelated areas. Object rows have a
    per-version id, inclusive bounds, and an optional verified persistent_id.
    """
    objects = list(objects)
    changes = []
    for cell in sorted(old.keys() | manual.keys()):
        if bounds is not None and not _contains(bounds, cell):
            continue
        before, after = old.get(cell, AIR), manual.get(cell, AIR)
        if before != after:
            changes.append(_record(cell, before, after, _object_at(objects, cell)))
    return _patch(base_version, objects, changes)


def _match(old, new_objects):
    persistent_id = old.get("persistent_id")
    if not persistent_id:
        return None, "unverified-object-identity"
    matches = [obj for obj in new_objects if obj.get("persistent_id") == persistent_id]
    if len(matches) != 1:
        reason = "object-missing" if not matches else "object-match-ambiguous"
        return None, reason
    new = matches[0]
    if any(old.get(field) != new.get(field) for field in ("bounds", "anchor", "geometry")):
        return new, "object-geometry-changed"
    return new, None


def _validate(patch):
    if patch["schema"] != SCHEMA:
        raise ValueError("unsupported district edit patch schema")
    if patch["conflicts"]:
        raise ValueError("resolve district edit conflicts before applying or rebasing this patch")
    cells = [tuple(row["cell"]) for row in patch["changes"]]
    if len(set(cells)) != len(cells):
        raise ValueError("district edit patch contains duplicate cell operations")


def rebase(patch, new_version, new, new_objects=(), choices=None):
    """Return (patch, conflicts), comparing each edit with a new base snapshot.

    Choices are keyed by the original cell. Use "upstream", "manual", or
    {"value": material, "cell": [x, y, z]} to rework an edit at a new location.
    A reworked cell may omit "cell" to stay in place.
    """
    _validate(patch)
    new_objects = list(new_objects)
    choices = choices or {}
    old_objects = {obj["id"]: obj for obj in patch["objects"]}
    changes, conflicts = [], []
    for row in patch["changes"]:
        cell = tuple(row["cell"])
        before, manual = row["before"], row["after"]
        upstream = new.get(cell, AIR)
        obj_id = row["object"]
        obj, reason = _match(old_objects[obj_id], new_objects) if obj_id else (None, None)
        if not reason and upstream != before and upstream != manual:
            reason = "overlapping-edits"
        if reason:
            choice = choices.get(cell)
            if choice == "upstream":
                continue
            if isinstance(choice, dict):
                cell = tuple(choice.get("cell", cell))
                manual, upstream = choice["value"], new.get(cell, AIR)
            elif choice != "manual":
                conflicts.append(dict(row, upstream=upstream, reason=reason,
                                      impact="object" if obj_id else "cell",
                                      new_object=obj and obj["id"]))
                continue
        if upstream != manual:
            changes.append(_record(cell, upstream, manual, _object_at(new_objects, cell)))
    result = _patch(new_version, new_objects, changes, conflicts)
    if not conflicts:
        _validate(result)
    return result, conflicts


def apply(world, patch, reverse=False):
    """Apply or undo a conflict-free patch to a world staging copy."""
    _validate(patch)
    if getattr(world, "version", patch["base_version"]) != patch["base_version"]:
        raise ValueError("district edit patch base version does not match the world")
    bounds = getattr(world, "bounds", None)
    if bounds is None and hasattr(world, "low"):
        bounds = world.low, world.low, world.high, world.high
    pending = []
    for row in patch["changes"]:
        x, y, z = row["cell"]
        before, after = row["before"], row["after"]
        if reverse:
            before, after = after, before
        if bounds is not None:
            xmin, zmin, xmax, zmax = bounds
            if not (xmin <= x < xmax and zmin <= z < zmax and 0 <= y < HEIGHT):
                raise ValueError(f"district edit outside world at {(x, y, z)}")
        current = world.get(x, y, z)
        if current == after:
            continue
        if current != before:
            raise ValueError(f"district edit mismatch at {(x, y, z)}: {current!r} vs {before!r}")
        pending.append((x, y, z, before, after))
    applied = []
    try:
        for x, y, z, before, after in pending:
            world.paint(x, z, y, y, after)
            applied.append((x, y, z, before))
    except Exception:
        for x, y, z, before in reversed(applied):
            world.paint(x, z, y, y, before)
        raise
    return len(pending)
