"""Mining rig, remote extractor and orbital lift block entries (S08 #3241)."""


def _panel(front, side, cap):
    return {"model": "faces", "faces": {"down": cap, "front": front, "side": side, "up": cap}}


def mining_blocks():
    """Return block entries reusing existing steel hull/port/eye textures."""
    return {
        "extractor_casing_t6": {"model": "faces", "faces": {"all": "tech_hull_shell_steel_t6"}},
        "extractor_casing_t7": {"model": "faces", "faces": {"all": "tech_hull_shell_steel_t7"}},
        "extractor_controller": _panel(
            "tech_hull_machine_eye_gold", "tech_hull_shell_steel_t6", "tech_hull_top_t5"
        ),
        "lift_collector": _panel(
            "tech_hull_port_drop_teal_t4", "tech_hull_shell_steel_t7", "tech_hull_top_t5"
        ),
        "lift_core": _panel(
            "tech_hull_machine_eye_gold", "tech_hull_shell_steel_t7", "tech_hull_top_t5"
        ),
        "rig_controller": _panel(
            "tech_hull_machine_eye_gold", "tech_hull_shell_steel_t6", "tech_hull_top_t4"
        ),
        "rig_t2": _panel(
            "tech_hull_port_drop_teal_t4", "tech_hull_shell_steel_t6", "tech_hull_top_t4"
        ),
        "rig_t4": _panel(
            "tech_hull_port_drop_teal_t4", "tech_hull_shell_steel_t6", "tech_hull_top_t4"
        ),
        "rig_t6": _panel(
            "tech_hull_port_drop_teal_t4", "tech_hull_shell_steel_t7", "tech_hull_top_t5"
        ),
    }
