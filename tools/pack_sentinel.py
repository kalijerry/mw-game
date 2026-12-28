"""Skin tiles of the rift sentinel: basalt armour, dark red cloth, bronze edge,
dark iron, ember crystal and molten glow."""
from pack_palette import ramp
from pack_warden import draw, skin

_BASALT = ramp("#17131a", "#241e26", "#342c35", "#453b45", "#5b4e58")
_CLOTH = ramp("#2a0d10", "#3f1316", "#59191a", "#732520", "#8f3527")
_BRONZE = ramp("#3f2012", "#68361a", "#9a5526", "#c57a35", "#e6a455")
_DARK = ramp("#0c0a0e", "#141117", "#1e1a21", "#29232c", "#383039")
_EMBER = ramp("#7a1f0a", "#b23a0c", "#e35f12", "#ff9424", "#ffd06a")
_GLOW = ramp("#f06a10", "#ff8c1c", "#ffb52e", "#ffd75c", "#fff0a8")


def sentinel_tiles(size):
    """The six sentinel tiles by name, drawn natively at `size`."""
    painters = skin(_BASALT, _CLOTH, _BRONZE, _DARK, _EMBER, _GLOW)
    return draw("sentinel", ("basalt", "cloth", "bronze", "dark", "ember", "glow"), painters, size)
