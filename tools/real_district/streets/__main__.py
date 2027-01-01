"""Render a plan-view diagnostic from a normalized district object table."""

from argparse import ArgumentParser
from collections import Counter
from pathlib import Path
from struct import pack
from zlib import compress, crc32
import json

from . import _raster, generate


COLORS = {
    "asphalt": (55, 60, 66), "pavement": (176, 165, 151),
    "plaza": (202, 177, 139), "gray": (117, 123, 131),
    "white": (248, 246, 232), "building": (117, 84, 74),
}


class Preview:
    def __init__(self, low, high):
        self.low, self.high = low, high
        self.surface = {}
        self.roads = {}
        self.materials = {}

    def paint(self, x, z, y0, y1, material):
        if y0 == y1 and material in COLORS:
            self.materials[x, z] = material


def _chunk(kind, payload):
    return pack(">I", len(payload)) + kind + payload + pack(">I", crc32(kind + payload))


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("data", type=Path)
    parser.add_argument("png", type=Path)
    parser.add_argument("--view", type=int, nargs=2, metavar=("LOW", "HIGH"))
    args = parser.parse_args()
    data = json.loads(args.data.read_text(encoding="utf-8"))
    radius = data.get("source", {}).get("half_width", 250)
    preview = Preview(-radius, radius)
    report = generate(preview, data)
    low, high = args.view or (-radius, radius)
    if not -radius <= low < high <= radius:
        parser.error("view must be inside the source window")
    for obj in data.get("buildings", []):
        for cell in _raster(obj["ring"], low, high):
            if cell not in preview.roads:
                preview.materials[cell] = "building"
    pixels = bytearray()
    for z in range(low, high):
        pixels.append(0)
        for x in range(low, high):
            cell = x, z
            shade = min(50, 2 * (preview.surface[cell] - report["surface_min"]))
            material = "plaza" if preview.roads.get(cell) == "plaza" else preview.materials.get(cell)
            pixels.extend(COLORS.get(material, (75 + shade, 115 + shade, 95 + shade)))
    size = high - low
    args.png.write_bytes(
        b"\x89PNG\r\n\x1a\n" + _chunk(b"IHDR", pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0))
        + _chunk(b"IDAT", compress(pixels)) + _chunk(b"IEND", b"")
    )
    print(json.dumps({**report, "roads": Counter(preview.roads.values())}, sort_keys=True))


if __name__ == "__main__":
    main()
