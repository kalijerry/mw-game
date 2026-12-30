"""Source shapes for the shaft and the eight- and sixteen-tooth gears."""

import json
from pathlib import Path


SOURCE = Path(__file__).resolve().parent.parent / "assets/packs/default/models/rigs/geartrain.json"
SHAPES = json.loads(SOURCE.read_text(encoding="utf-8"))
RIGS = {name: lambda shape=shape: shape for name, shape in SHAPES.items()}
BLOCKS = {name: name for name in SHAPES}
CELLS = None
