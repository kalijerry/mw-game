"""Cleanroom blocks that wear the hand-drawn tiles: panels, lit ceilings, filters, the air shower and the gauge.

The tiles are originals (`pack_handdrawn.NEW`); this module only says which face shows which tile. Lights mirror
`mw_content::shard_blocks`, the air shower's boxes mirror `mw_mod_blocks::door_boxes`.
"""

LIGHT = {"cleanroom_ceiling": {"level": 14, "color": "#e0f4ff"}, "yellowroom_ceiling": {"level": 14, "color": "#ffc454"},
         "plant_filter_yellow_lit": {"level": 7, "color": "#ffc454"},
         "plant_filter_t1_lit": {"level": 3, "color": "#7fe8ff"},
         "plant_filter_t2_lit": {"level": 3, "color": "#7fe8ff"},
         "plant_filter_t3_lit": {"level": 3, "color": "#7fe8ff"},
         "plant_gauge_ready": {"level": 4, "color": "#ff564a"}, "plant_gauge_lit": {"level": 4, "color": "#60ff96"}}


def _cube(tile, down=None, up=None):
    if down is None and up is None:
        return {"model": "faces", "faces": {"all": tile}}
    return {"model": "faces", "faces": {"front": tile, "side": tile, "up": up or tile, "down": down or tile}}


def _box(lo, hi, **faces):
    return {"from": lo, "to": hi, "faces": faces}


def _shower(open_):
    """Two jambs with nozzles and, while closed, a leaf between them. The nozzles light up as the leaf slides away."""
    nozzle = "air_shower_active" if open_ else "air_shower_open"
    boxes = [_box([0, 0, 0], [2, 16, 16], all="cleanroom_wall", east=nozzle), _box([14, 0, 0], [16, 16, 16], all="cleanroom_wall", west=nozzle)]
    if not open_:
        boxes.append(_box([2, 0, 6], [14, 16, 10], all="air_shower_closed"))
    return {"feature": "factory", "model": "faces", "faces": {"all": "air_shower_closed"}, "parts": {"boxes": boxes}}


def cleanroom_blocks():
    """Entries without the base: prefix."""
    out = {"cleanroom_wall": _cube("cleanroom_wall"), "yellowroom_wall": _cube("yellowroom_wall"),
           "cleanroom_ceiling": _cube("cleanroom_wall", down="cleanroom_ceiling"),
           "yellowroom_ceiling": _cube("yellowroom_wall", down="yellowroom_ceiling"),
           "plant_esd_floor": _cube("cleanroom_esd_floor"), "yellowroom_floor": _cube("yellowroom_esd_floor"),
           "yellowroom_window": {**_cube("yellowroom_uv_window"), "render": "translucent"},
           "plant_exhaust": _cube("exhaust_vent"),
           "air_shower": _shower(False), "air_shower_open": _shower(True)}
    for state, down in (("", "filter_t1"), ("_ready", "filter_t1"), ("_lit", "yellowroom_filter_active")):
        out["plant_filter_yellow" + state] = _cube("yellowroom_wall", down=down)
    for grade in (1, 2, 3):
        for state, down in (("", f"filter_t{grade}"), ("_ready", f"filter_t{grade}"), ("_lit", f"filter_t{grade}_active")):
            out[f"plant_filter_t{grade}{state}"] = _cube(f"filter_t{grade}", down=down, up="cleanroom_wall")
    # Off (no hall here) and alarm share a tile; only the alarm twin gives light.
    for state, tile in (("", "pressure_ind_warn"), ("_ready", "pressure_ind_warn"), ("_lit", "pressure_ind_ok")):
        out["plant_gauge" + state] = _cube(tile, down="cleanroom_wall", up="cleanroom_wall")
    for key, light in LIGHT.items():
        out[key]["light"] = dict(light)
    return out
