"""Cooling-water, cold and cryogenic pipes, and the distributing transfer nodes: joined conduits in the shared
pipe shape, told apart by colour and thickness."""
from pack_parts import conduit_parts

# block: (core radius in pixels, rail, core, glow)
PIPES = {"cooling_water_pipe": (3, "rig_green", "rig_water", "rig_cyan"),
         "cooling_water_main": (4, "rig_green", "rig_water", "rig_cyan"),
         "cold_pipe": (3, "rig_steel", "rig_cyan", "rig_light"),
         "cold_pipe_lagged": (3, "rig_white", "rig_cyan", "rig_white"),
         "cold_main": (4, "rig_steel", "rig_cyan", "rig_light"),
         "cold_main_lagged": (5, "rig_white", "rig_cyan", "rig_white"),
         "cryo_pipe": (3, "rig_white", "rig_light", "rig_cyan"),
         "cryo_pipe_vacuum": (4, "rig_bright", "rig_light", "rig_cyan")}

# node: the colour of its thick hub, after the mark its shell face used to carry
NODES = {"transfer_node": "rig_violet", "transfer_node_near": "rig_green",
         "transfer_node_even": "rig_brass"}


def cold_pipes():
    out = {}
    for name, hub in NODES.items():
        parts = conduit_parts("pipe", 3)
        parts["params"].update(lo=3, hi=13, lot=4.5, hit=11.5, bar=4.5, core=hub)
        out[name] = {"feature": "factory", "model": "connector", "core": hub, "arm": "pipe_t3_arm", "radius_px": 5,
                     "parts": parts}
    for name, (radius, rail, core, glow) in PIPES.items():
        parts = conduit_parts("fluid_pipe", 1, name=name)
        lo, hi = 8 - radius, 8 + radius
        parts["params"].update(lo=lo, hi=hi, lot=lo + 1.0, hit=hi - 1.0, bar=lo + 1.0, rail=rail, core=core, glow=glow,
                               ring="tube_ring_t1")
        out[name] = {"feature": "factory", "model": "connector", "core": core, "arm": core, "radius_px": radius,
                     "parts": parts}
    return out
