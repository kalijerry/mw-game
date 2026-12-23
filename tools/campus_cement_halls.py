"""水泥厂区的大厂房：北排是蒸汽时代的磨和电气时代的干法烧成，中排两座长窑和磨水泥，南排立磨和预制件。能开工，也导出成一键图纸。"""
from campus_car_halls import lights, rooftop, show_windows
from campus_car_yard import BLUE
from campus_hall import Hall, stations
from campus_ship_halls import skylights

KIND = stations("cement")
CRUSH, RAW, HEAT, KILN, COOL, FINISH, CAST = (f"cement_{k}_t3" for k in ("crusher", "raw_mill", "preheater", "kiln", "cooler", "finish_mill", "caster"))
CALCINE, SHORT, SLAG = (f"cement_{k}_t4" for k in ("precalciner", "short_kiln", "slag_mill"))
LOAD = "plant_loader"
TERMINAL = "plant_terminal_cement"
XS, ZS, TOP = (-40, 24), (-72, -16), 20
# 西墙外各料抽屉柜的位置和数量，够样板连着跑很久。
FEEDS = (("limestone", -68, 1536), ("clay", -64, 512), ("coal", -60, 1024), ("sand", -56, 1024), ("cobble", -52, 1024), ("slag", -48, 512))


def cement_hall(s):
    s.hall(XS, ZS, TOP - 1, accent=BLUE, bay=11, bands=((15, 17),))
    hall = Hall(s, "cement_hall", XS, ZS, TOP, TERMINAL)
    show_windows(s, XS, ZS[1], (2, 11))
    s.trusses(XS, ZS, TOP - 2, 11)
    skylights(s, XS, ZS, TOP)
    for z in (-57, -41, -23):
        lights(s, XS, z, TOP - 3)
    hall.row([CRUSH, RAW, HEAT, LOAD], -37, -62, KIND)
    hall.row([CALCINE, SHORT, COOL], -6, -62, KIND)
    hall.row([KILN, KILN], -37, -46, KIND)
    hall.row([COOL, FINISH], 1, -46, KIND)
    hall.row([SLAG, LOAD], -37, -30, KIND)
    hall.row([CAST, LOAD], -18, -30, KIND)
    rooftop(s, XS, ZS, TOP + 1)
    for item, z, count in FEEDS:
        hall.feed("west", z, item, count)
    hall.ship("east", -30)
    return hall.finish(door=-4)


HALLS = (cement_hall,)
