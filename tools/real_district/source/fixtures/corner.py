"""Small, self-contained CityGML street corner with two release snapshots."""

from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

ORIGIN = (35.6595, 139.7005)
HEADER = ('<core:CityModel xmlns:core="http://www.opengis.net/citygml/2.0" '
          'xmlns:gml="http://www.opengis.net/gml" xmlns:f="urn:fixture">')
PARTIAL = [(35.657, 139.6975), (35.657, 139.7035), (35.662, 139.7035), (35.662, 139.6975)]
CORNER = [(35.65945, 139.70046), (35.65945, 139.70049),
          (35.65948, 139.70049), (35.65948, 139.70046)]


def polygon(vertices, altitude, kind="Polygon"):
    coordinates = " ".join(f"{lat} {lon} {altitude}" for lat, lon in vertices)
    return (f'<gml:{kind}><gml:exterior><gml:LinearRing><gml:posList srsName="urn:ogc:def:crs:EPSG::6697">'
            f'{coordinates}</gml:posList></gml:LinearRing></gml:exterior></gml:{kind}>')


def snapshot(path, release=1, *, terrain=True, extra=None):
    elevation = 10 + release
    building = (f'<core:cityObjectMember><f:Building gml:id="corner">'
                f'<f:lod0FootPrint>{polygon(CORNER + CORNER[:1], elevation)}</f:lod0FootPrint>'
                f'<f:storeysAboveGround>{release}</f:storeysAboveGround></f:Building></core:cityObjectMember>')
    road = (f'<core:cityObjectMember><f:Road gml:id="side-street"><f:lod1MultiSurface>'
            f'{polygon(CORNER + CORNER[:1], elevation)}</f:lod1MultiSurface>'
            '</f:Road></core:cityObjectMember>')
    tin = (polygon([PARTIAL[0], PARTIAL[1], PARTIAL[2], PARTIAL[0]], elevation, "Triangle")
           + polygon([PARTIAL[0], PARTIAL[2], PARTIAL[3], PARTIAL[0]], elevation, "Triangle"))
    entries = {"udx/bldg/53393585_bldg_6697.gml": building,
               "udx/bldg/53393596_bldg_6697.gml": building,
               "udx/tran/53393596_tran_6697.gml": road}
    if terrain:
        entries["udx/dem/533935_dem_6697.gml"] = tin
    if extra:
        entries[extra] = ""
    with ZipFile(path, "w") as archive:
        for name, document in entries.items():
            archive.writestr(ZipInfo(name), HEADER + document + "</core:CityModel>", ZIP_DEFLATED)
    return path
