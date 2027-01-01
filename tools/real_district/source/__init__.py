"""Stream the selected CityGML layers into a common local-metre object table."""

from collections import Counter
from dataclasses import dataclass
from functools import cached_property
from hashlib import file_digest
from math import cos, isfinite, radians, sin
from pathlib import Path, PurePosixPath
from statistics import median
from xml.etree import ElementTree as ET
from zipfile import BadZipFile, ZipFile
import json
import stat

LAYERS = {"dem": "terrain", "bldg": "buildings", "tran": "roads",
          "frn": "furniture", "veg": "vegetation"}
RELEASE = json.loads(Path(__file__).with_name("release.json").read_text(encoding="utf-8"))
GML = "{http://www.opengis.net/gml}"


@dataclass(frozen=True)
class Region:
    latitude: float = 35.6595
    longitude: float = 139.7005
    half_width: int = 250
    buffer: int = 32

    def __post_init__(self):
        if not (-90 < self.latitude < 90 and -180 <= self.longitude <= 180
                and 0 < self.half_width <= 1000 and 0 <= self.buffer <= 256):
            raise ValueError("invalid local projection origin or window dimensions")

    @cached_property
    def scale(self):
        # First-order tangent plane on the GRS80 ellipsoid of JGD2011.
        latitude = radians(self.latitude)
        e2 = 0.00669438002290
        q = 1 - e2 * sin(latitude) ** 2
        return 6378137 * cos(latitude) / q**0.5, 6378137 * (1 - e2) / q**1.5

    def project(self, lat, lon, altitude):
        east, south = self.scale
        return radians(lon - self.longitude) * east, radians(self.latitude - lat) * south, altitude

    def intersects(self, vertices):
        limit = self.half_width + self.buffer
        return bool(vertices) and all(
            min(point[i] for point in vertices) <= limit
            and max(point[i] for point in vertices) >= -limit for i in (0, 1)
        )

    def includes(self, member, layer):
        mesh = member.stem.split("_", 1)[0]
        if len(mesh) not in (6, 8) or not mesh.isdecimal():
            return False
        lat = int(mesh[:2]) / 1.5 + int(mesh[4]) / 12
        lon = 100 + int(mesh[2:4]) + int(mesh[5]) / 8
        step_lat, step_lon = ((1 / 120, 1 / 80) if len(mesh) == 8 else (1 / 12, 1 / 8))
        if layer != "dem" and len(mesh) == 6:
            return False
        if len(mesh) == 8:
            lat += int(mesh[6]) * step_lat
            lon += int(mesh[7]) * step_lon
        return self.intersects([self.project(lat, lon, 0),
                                self.project(lat + step_lat, lon + step_lon, 0)])


def digest(path):
    with open(path, "rb") as archive:
        return file_digest(archive, "sha256").hexdigest()


def _name(element):
    return element.tag.rsplit("}", 1)[-1]


def _elements(stream, target):
    stack = []
    for event, element in ET.iterparse(stream, ("start", "end")):
        if event == "start":
            if not stack and _name(element) != "CityModel":
                raise ValueError("expected CityGML CityModel")
            crs = element.get("srsName")
            if crs and (crs.rsplit(":", 1)[-1].rsplit("/", 1)[-1] != "6697"):
                raise ValueError(f"unsupported coordinate reference system: {crs}")
            stack.append(element)
            continue
        stack.pop()
        if _name(element) == target:
            yield element
            stack[-1].remove(element)
        elif len(stack) == 1:
            stack[-1].remove(element)


def _points(element, region):
    points = []
    for coord in element.iter():
        if coord.tag in (GML + "posList", GML + "pos") and coord.text:
            values = [float(value) for value in coord.text.split()]
            if len(values) % 3 or not all(map(isfinite, values)):
                raise ValueError("invalid EPSG:6697 coordinate triplets")
            for lat, lon, alt in zip(values[::3], values[1::3], values[2::3]):
                if not (-90 <= lat <= 90 and -180 <= lon <= 180):
                    raise ValueError("EPSG:6697 expects latitude, longitude, height")
                points.append(region.project(lat, lon, alt))
    return points


def _polygons(element, region):
    for polygon in element.iter(GML + "Polygon"):
        exterior = polygon.find(GML + "exterior")
        if exterior is None:
            continue
        points = _points(exterior, region)
        if points and points[0] == points[-1]:
            points.pop()
        if len(set((x, z) for x, z, _ in points)) >= 3:
            yield points


def _attr(obj, name, convert=str):
    value = obj.findtext("{*}" + name)
    return convert(value.strip()) if value and value.strip() else None


def _area(points):
    return abs(sum(x * b - a * z for (x, z, _), (a, b, _) in
                   zip(points, points[1:] + points[:1]))) / 2


def _features(obj, layer, region, member):
    ident = obj.get(GML + "id")
    if not ident:
        return
    if layer in ("frn", "veg"):
        geometry = next(obj.iter(GML + "Point"), obj)
        points = _points(geometry, region)
        if points:
            spans = list(zip(*points))
            x, z = [(min(span) + max(span)) / 2 for span in spans[:2]]
            y = min(spans[2])
            function, category = _attr(obj, "function"), _attr(obj, "class")
            code = function or category
            kind = {"2000": "rail", "4200": "lamp", "4900": "signal", "8160": "bench"}.get(code, code)
            if layer == "veg":
                kind = ("cover" if _name(obj) == "PlantCover" else
                        "shrub" if category in ("2", "3") else "tree")
            result = dict(id=ident, x=x, z=z, elevation=y, height=max(spans[2]) - y,
                          kind=kind or _name(obj), code=code, source=member,
                          confidence="point" if geometry is not obj else "geometry-bounds")
            if layer == "frn" and code in ("1010", "1020", "1030", "1040", "1110", "1120"):
                result["kind"] = "marking"
                for detail in ("lod3Geometry", "lod2Geometry", "lod1Geometry"):
                    model = obj.find("{*}" + detail)
                    if model is not None:
                        result["rings"] = [[(x, z) for x, z, _ in ring] for ring in _polygons(model, region)]
                        break
            yield result
        return
    if layer == "bldg":
        for detail in ("lod0FootPrint", "lod0RoofEdge", "lod1Solid"):
            polygons = [ring for geom in obj.findall("{*}" + detail)
                        for ring in _polygons(geom, region) if _area(ring) > 0.01]
            if polygons:
                points = min(polygons, key=lambda ring: (round(min(p[2] for p in ring), 2), -_area(ring)))
                height = _attr(obj, "measuredHeight", float)
                floors = _attr(obj, "storeysAboveGround", int)
                yield dict(id=ident, ring=[(x, z) for x, z, _ in points],
                           elevation=median(p[2] for p in points),
                           height=height if height and 0 < height < 9999 else None,
                           floors=floors if floors and 0 < floors < 9999 else None,
                           source=member, confidence=detail)
                return
    if layer == "tran":
        elevated = (_attr(obj, "relativeToTerrain") == "entirelyAboveTerrain"
                    or (_name(obj) == "Road" and _attr(obj, "function") in ("1", "5")))
        surfaces = list(obj.iterfind(".//{*}TrafficArea")) if _name(obj) in ("Road", "Square", "Track") else []
        for surface in [obj] + surfaces:
            for detail in ("lod3MultiSurface", "lod2MultiSurface", "lod1MultiSurface"):
                polygons = [ring for geom in surface.findall("{*}" + detail) for ring in _polygons(geom, region)]
                if not polygons:
                    continue
                function = _attr(surface, "function") or ""
                kind = {"Track": "walk", "Square": "plaza"}.get(_name(obj), "road")
                if function.startswith("2") and _name(surface) == "TrafficArea":
                    kind = "walk"
                for index, ring in enumerate(polygons):
                    yield dict(id=f"{surface.get(GML + 'id', ident)}/{index}", kind=kind,
                               ring=[(x, z) for x, z, _ in ring], elevation=median(p[2] for p in ring),
                               source=member, confidence=detail, elevated=elevated)
                break


def _members(archive):
    members = archive.infolist()
    if len(members) > 50_000 or sum(info.file_size for info in members) > 8_000_000_000:
        raise ValueError("archive exceeds expanded size or entry limit")
    seen = set()
    for info in members:
        path = PurePosixPath(info.filename)
        name = info.filename.rstrip("/").casefold()
        if (path.is_absolute() or ".." in path.parts or "\\" in info.filename
                or ":" in info.filename or name in seen or stat.S_ISLNK(info.external_attr >> 16)):
            raise ValueError(f"unsafe archive entry: {info.filename}")
        if info.file_size > 1_000_000_000:
            raise ValueError(f"archive entry exceeds expanded size limit: {info.filename}")
        seen.add(name)
        if path.suffix.lower() == ".gml" and len(path.parts) >= 3 and path.parts[-3] == "udx":
            yield path, info


def load(archive_path, *, region=Region(), layers=tuple(LAYERS), sha256=None, version=None):
    """Check the selected release, then stream buffered, deduplicated features."""
    archive_path = Path(archive_path)
    layers = tuple(layers)
    if not layers or set(layers) - LAYERS.keys():
        raise ValueError(f"unknown or empty layer selection: {layers}")
    size = archive_path.stat().st_size
    frozen = version == RELEASE["version"] or archive_path.name == RELEASE["filename"] or size == RELEASE["bytes"]
    if frozen and size != RELEASE["bytes"]:
        raise ValueError(f"frozen archive length mismatch: {size} bytes")
    if size > 2_000_000_000:
        raise ValueError("compressed archive exceeds size limit")
    checksum = digest(archive_path)
    if (sha256 and checksum != sha256) or (frozen and checksum != RELEASE["sha256"]):
        raise ValueError(f"archive SHA-256 mismatch: {checksum}")
    data = {layer: [] for layer in LAYERS.values()}
    seen = {layer: set() for layer in layers}
    counts = Counter()
    try:
        with ZipFile(archive_path) as archive:
            for path, info in sorted(_members(archive)):
                layer = path.parts[-2]
                if layer not in seen or not region.includes(path, layer):
                    continue
                with archive.open(info) as stream:
                    counts[layer] += 1
                    terrain = layer == "dem"
                    for element in _elements(stream, "Triangle" if terrain else "cityObjectMember"):
                        if terrain:
                            points = _points(element, region)
                            if len(points) >= 3 and region.intersects(points[:3]):
                                triangle = tuple(points[:3])
                                key = tuple(sorted(triangle))
                                if key not in seen[layer]:
                                    data["terrain"].append(triangle)
                                seen[layer].add(key)
                            continue
                        for feature in _features(element[0], layer, region, info.filename) if len(element) else ():
                            if feature["id"] in seen[layer]:
                                continue
                            vertices = feature.get("ring") or [(feature["x"], feature["z"])]
                            if region.intersects(vertices):
                                data[LAYERS[layer]].append(feature)
                                seen[layer].add(feature["id"])
    except (BadZipFile, ET.ParseError, RuntimeError, EOFError) as exc:
        raise ValueError(f"invalid or truncated CityGML archive: {exc}") from exc
    missing = [layer for layer in layers if not data[LAYERS[layer]]]
    required = [layer for layer in missing if layer in ("dem", "bldg", "tran")]
    if required:
        raise ValueError(f"required CityGML layers empty or missing: {', '.join(required)}")
    points = {layer: [vertex for triangle in data["terrain"] for vertex in triangle]
              if layer == "dem" else [
                  (x, z, entry["elevation"]) for entry in data[LAYERS[layer]]
                  for x, z in (entry.get("ring") or [(entry["x"], entry["z"])])]
              for layer in layers}
    bounds = {layer: [[round(min(axis), 3), round(max(axis), 3)] for axis in zip(*vertices)]
              for layer, vertices in points.items()}
    samples = {round(y, 8) for x, z, y in points.get("dem", [])
               if -region.half_width <= x < region.half_width and -region.half_width <= z < region.half_width}
    data["source"] = dict(version=RELEASE["version"] if frozen else version, sha256=checksum,
                          bytes=size, crs="EPSG:6697", origin=[region.latitude, region.longitude],
                          half_width=region.half_width, buffer=region.buffer, files=dict(counts),
                          objects={layer: len(data[name]) for layer, name in LAYERS.items()},
                          dem_sample_range=[min(samples), max(samples)] if samples else None,
                          bounds_xzy=bounds, missing=missing,
                          missing_building_attributes={
                              name: sum(entry[name] is None for entry in data["buildings"])
                              for name in ("height", "floors")})
    return data
