"""复查已抽样窗口，仅取统计数。网络失败不会写入本地清单。"""
import json
from math import cos, radians
from urllib.parse import urlencode
from urllib.request import urlopen
from xml.etree.ElementTree import fromstring

SAMPLES = {
    "FR": [(48.8530, 2.3440), (48.8865, 2.3408), (48.8567, 2.3610)],
    "US": [(40.7237, -73.9983), (40.7033, -73.9895), (40.7580, -73.9855)],
}


def count(code, lat, lon):
    dy = 0.002248
    dx = 250 / (111320 * cos(radians(lat)))
    if code == "US":
        endpoint = "https://data.cityofnewyork.us/resource/5zhs-2jue.json"
        params = {"$select": "count(*) as count, count(height_roof) as heights",
                  "$where": f"within_box(the_geom,{lat+dy},{lon-dx},{lat-dy},{lon+dx})"}
    elif code == "FR":
        endpoint = "https://data.geopf.fr/wfs/ows"
        params = dict(service="WFS", request="GetFeature", version="2.0.0",
                      typenames="BDTOPO_V3:batiment", resultType="hits",
                      bbox=f"{lon-dx},{lat-dy},{lon+dx},{lat+dy},urn:ogc:def:crs:OGC:1.3:CRS84")
    else:
        raise ValueError(code)
    with urlopen(endpoint + "?" + urlencode(params), timeout=30) as response:
        result = response.read(65536)
    if code == "FR":
        return {"count": int(fromstring(result).attrib["numberMatched"])}
    row, = json.loads(result)
    return {k: int(row[k]) for k in ("count", "heights")}


if __name__ == "__main__":
    for region, sites in SAMPLES.items():
        for center in sites:
            print(region, center, count(region, *center))
