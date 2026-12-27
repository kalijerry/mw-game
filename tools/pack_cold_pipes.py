"""Cooling-water and cold pipes: joined conduits in the shared pipe shape, told apart by colour and thickness."""
from pack_parts import conduit_parts

# block: (core radius in pixels, rail, core, glow)
PIPES = {"cooling_water_pipe": (3, "rig_green", "rig_water", "rig_cyan"),
         "cooling_water_main": (5, "rig_green", "rig_water", "rig_cyan"),
         "cold_pipe": (3, "rig_steel", "rig_cyan", "rig_light"),
         "cold_pipe_lagged": (4, "rig_white", "rig_cyan", "rig_white"),
         "cold_main": (5, "rig_steel", "rig_cyan", "rig_light"),
         "cold_main_lagged": (6, "rig_white", "rig_cyan", "rig_white")}


def cold_pipes():
    out = {}
    for name, (radius, rail, core, glow) in PIPES.items():
        parts = conduit_parts("fluid_pipe", 1, name=name)
        lo, hi = 8 - radius, 8 + radius
        parts["params"].update(lo=lo, hi=hi, lot=lo + 1.0, hit=hi - 1.0, bar=lo + 1.0, rail=rail, core=core, glow=glow,
                               ring="tube_ring_t1")
        out[name] = {"feature": "factory", "model": "connector", "core": core, "arm": core, "radius_px": radius,
                     "parts": parts}
    return out
