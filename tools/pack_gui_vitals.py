"""Original pixel vital sprites (hearts, armor, food, air), precision crosshair, and title emblem."""
from pack_gui_kit import (
    CU, D, DNG, FLU, PRC, PWR,
    draw_matrix, img_new, px, rgba, scale_px,
)

PAL_VITAL = {
    "o": rgba("#0b1014"), "e": rgba("#24303a"), "i": rgba("#151e25"),
    "r": rgba("#d63a3e"), "R": rgba("#ff7a76"), "d": rgba("#851e24"),
    "w": rgba("#fff4ea"), "b": rgba("#f08a24"), "B": rgba("#ffe07a"),
    "s": rgba("#7890a4"), "S": rgba("#c4d8e8"), "k": rgba("#435463"),
    "c": CU[3], "f": rgba("#d48a3c"), "F": rgba("#f5c678"),
    "n": rgba("#8c4f1d"), "a": FLU[2], "A": FLU[3], "q": FLU[1],
}

def _mat(s):
    return s.strip().splitlines()

HEART_FULL = _mat("""
.ooo...ooo.
orRro.orRro
oRwrroorRro
orrrrorrrro
orrrrrrrrdo
orrrrrrrrdo
.orrrrrrdo.
..orrrrdo..
...orrdo...
....odo....
.....o.....
""")
HEART_HALF = _mat("""
.ooo...ooo.
orRro.oeeeo
oRwrrooiiio
orrrrooiiio
orrrroiieio
orrrroiiio.
.orrroiio..
..orroiio..
...orrio...
....odo....
.....o.....
""")
HEART_EMPTY = _mat("""
.ooo...ooo.
oeeeo.oeeeo
oeiiioeiiio
oiiiiiiieio
oiiiiiiiiio
oiiiiiiieio
.oiiiiiio..
..oiiiio...
...oiio....
....oo.....
.....o.....
""")
HEART_BURN_FULL = _mat("""
.ooo...ooo.
obBbo.obBbo
oBwbboobBbo
obrrbobrrbo
obrrrrrrrbo
obrrrrrrrbo
.obrrrrrbo.
..obrrrbo..
...obrbo...
....obo....
.....o.....
""")
HEART_BURN_HALF = _mat("""
.ooo...ooo.
obBbo.oeeeo
oBwbbooiiio
obrrbooiiio
obrrroiieio
obrrroiiio.
.obrroiio..
..obroiio..
...obrio...
....obo....
.....o.....
""")
ARMOR_FULL = _mat("""
..ooooooo..
.oSSSSSSSo.
oSSssSssSSo
oSssscsSsko
oSsscccsSko
oSssscsSkko
ossssskkkko
.osssskkko.
..ossskko..
...ossko...
....ooo....
""")
ARMOR_HALF = _mat("""
..ooooooo..
.oSSSSeeeo.
oSSssSiiio.
oSsssciiio.
oSsssciiio.
oSssseiiio.
osssseiiio.
.ossseiio..
..ossiio...
...osio....
....oo.....
""")
ARMOR_EMPTY = _mat("""
..ooooooo..
.oeeeeeeeo.
oeiiiiiiio.
oeiiiiiiio.
oeiiiiiiio.
oeiiiiiiio.
oeiiiiiiio.
.oiiiiiio..
..oiiiio...
...oiio....
....oo.....
""")
FOOD_FULL = _mat("""
...ooooo...
.ooFFFFFoo.
oFFwFFnFFfo
oFfffnffffo
oFffnffnffo
offfffffffn
offffffffno
onfffffffno
.onnnnnnno.
..ooooooo..
...........
""")
FOOD_HALF = _mat("""
...ooooo...
.ooFFFeeoo.
oFFwFFiiieo
oFfffniiieo
oFffnfiiieo
offfffiiieo
offfffiiieo
onffffiiio.
.onnnniio..
..ooooooo..
...........
""")
FOOD_EMPTY = _mat("""
...ooooo...
.ooeeeeeoo.
oeiiiiiiieo
oeiiiiiiieo
oeiiiiiiieo
oeiiiiiiieo
oeiiiiiiieo
oeiiiiiiio.
.oiiiiiiio.
..ooooooo..
...........
""")
AIR_FULL = _mat("""
...ooooo...
.ooAAAAAoo.
oAAwwAAAaao
oAwwAAaaaao
oAAaaaaaaqo
oAaaaaaaqqo
oaaaaaaqqqo
.oaaaaqqqo.
..ooqqqoo..
....ooo....
...........
""")
AIR_POP = _mat("""
.o...o...o.
..A..A..A..
...o...o...
o.A.....A.o
....a.a....
o..A...A..o
...o...o...
..A..a..A..
.o...o...o.
...........
...........
""")
CROSSHAIR = _mat("""
................
................
.......oo.......
......oWWo......
......oWWo......
......oSSo......
...oo.oooo.oo...
..oWWooCCooWWo..
..oWWooCCooWWo..
...oo.oooo.oo...
......oSSo......
......oWWo......
......oWWo......
.......oo.......
................
................
""")


def _title_emblem(k=1):
    """48x48 original 「暮锻曜仪」 pixel totem emblem: forged crest, astrolabe ring & forge star."""
    img = img_new(48, 48)
    cx, cy = 23.5, 23.5
    for y in range(48):
        for x in range(48):
            dx, dy = x - cx, y - cy
            dist = (dx * dx + dy * dy) ** 0.5
            man = abs(dx) + abs(dy)
            # 外六边形/八角锻铁徽章盾底
            oct_r = max(abs(dx), abs(dy), man * 0.72)
            if oct_r <= 21.8:
                if oct_r >= 20.5:
                    col = D["out"]
                elif oct_r >= 19.0:
                    col = CU[4] if (dx + dy) < 0 else CU[1]
                elif oct_r >= 17.6:
                    col = CU[2] if (dx + dy) < 4 else CU[0]
                else:
                    col = D["base"] if (x + y) % 2 == 0 else D["base_lo"]
                px(img, x, y, col)
            # 精密曜仪刻度环
            if 13.0 <= dist <= 15.2:
                col = D["spec"] if (dx + dy) < 0 else D["mid"]
                if dist < 13.8:
                    col = D["out"]
                px(img, x, y, col)
            # 内部深邃表盘底
            if dist < 13.0:
                px(img, x, y, D["rec"] if dist > 9.5 else D["rec_in"])
            # 中心锻造暖铜曜星（四角大菱晶 + 四向斜光针）
            star_main = abs(dx) * 0.65 + abs(dy) * 0.65
            cross_arm = min(abs(dx), abs(dy))
            if (cross_arm <= 2.2 and max(abs(dx), abs(dy)) <= 12.0) or star_main <= 7.2:
                if max(abs(dx), abs(dy)) > 10.8 or (star_main > 6.3 and cross_arm > 1.6):
                    px(img, x, y, CU[1])
                elif dist <= 3.0:
                    px(img, x, y, PRC[3] if dist <= 1.6 else PRC[2])
                elif (dx + dy) < 0:
                    px(img, x, y, CU[5] if dist <= 5.5 else CU[4])
                else:
                    px(img, x, y, CU[3] if dist <= 6.5 else CU[2])
            # 四向斜角青铜星芒
            if abs(abs(dx) - abs(dy)) <= 0.9 and 3.5 <= max(abs(dx), abs(dy)) <= 8.5:
                px(img, x, y, PWR[3] if (dx + dy) < 0 else PWR[1])
    # 八向表盘刻度与四向铜铆钉
    for x, y in ((23, 3), (24, 3), (23, 44), (24, 44), (3, 23), (3, 24), (44, 23), (44, 24)):
        px(img, x, y, CU[5])
    for x, y in ((10, 10), (37, 10), (10, 37), (37, 37)):
        px(img, x, y, CU[4])
        px(img, x + 1, y + 1, CU[0])
    # 底部小型铁砧基座剪影装饰
    for y in range(38, 42):
        w_half = 5 if y == 38 else (3 if y == 39 else 6)
        for x in range(24 - w_half, 24 + w_half):
            px(img, x, y, D["spec"] if y == 38 else (D["lit"] if y == 39 else D["sub"]))
    return scale_px(img, k)


def vital_tiles(k=1):
    pal_cross = {"o": D["out"], "W": rgba("#f2ede2"), "S": D["spec"], "C": CU[4]}
    sprites = {
        "vital_heart_full": HEART_FULL,
        "vital_heart_half": HEART_HALF,
        "vital_heart_empty": HEART_EMPTY,
        "vital_heart_burn_full": HEART_BURN_FULL,
        "vital_heart_burn_half": HEART_BURN_HALF,
        "vital_armor_full": ARMOR_FULL,
        "vital_armor_half": ARMOR_HALF,
        "vital_armor_empty": ARMOR_EMPTY,
        "vital_food_full": FOOD_FULL,
        "vital_food_half": FOOD_HALF,
        "vital_food_empty": FOOD_EMPTY,
        "vital_air_full": AIR_FULL,
        "vital_air_pop": AIR_POP,
    }
    out = {name: draw_matrix(grid, PAL_VITAL, k) for name, grid in sprites.items()}
    out["crosshair"] = draw_matrix(CROSSHAIR, pal_cross, k)
    out["title_emblem"] = _title_emblem(k)
    return out
