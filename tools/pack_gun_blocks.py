"""舰炮方块，沿用载具的零件画法和材质。"""


def gun_blocks(box, entry):
    """与载具共用方盒、材质和部件登记函数。"""
    def _gun_ring(width):
        lo, hi = 8 - width, 8 + width
        return [box([0, 0, 0], [16, 3, 16], "vehicle_frame"), box([lo, 3, lo], [hi, 10, hi], "vehicle_hub"),
                box([lo + 1, 10, lo + 1], [hi - 1, 16, hi - 1], "vehicle_frame")]

    def _gun_loader():
        return [box([1, 0, 1], [15, 4, 15], "vehicle_frame"), box([3, 4, 3], [7, 14, 13], "vehicle_brass"),
                box([9, 4, 3], [13, 14, 13], "vehicle_brass"), box([2, 14, 2], [14, 16, 14], "vehicle_frame")]

    return {
        "gun_ring_light": entry(_gun_ring(5), "vehicle_frame"),
        "gun_ring_heavy": entry(_gun_ring(7), "vehicle_frame"),
        "gun_barrel": {"feature": "factory", "model": "faces", "faces": {"all": "vehicle_hub"}},
        "gun_loader": entry(_gun_loader(), "vehicle_brass"),
    }
