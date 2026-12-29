//! 海战区：一片海、一艘停好的铁甲舰、两艘靶船和一个码头。只搭场景，玩法全用主干现成的。

use crate::hosted::{at, fill};
use mw_network::authority::Scene;

/// 海面的水平范围（含两端），相对场景原点。
const SEA: ([i32; 2], [i32; 2]) = ([-48, -90], [48, -4]);
/// 海底往上几层水；最上一层和地面最上层齐平。
const DEEP: i32 = 7;
/// 码头面那一层：和自己船的甲板差不多高。
pub(crate) const PIER: i32 = 2;
/// 踩上去把这一区重来一遍的台子，在码头面上。
pub(crate) const RESET_PAD: [i32; 2] = [7, 3];

/// 一艘船的外形：中线 `x`、船尾和船头的 `z`、半宽。
#[derive(Clone, Copy)]
struct Hull {
    x: i32,
    stern: i32,
    bow: i32,
    half: i32,
    plate: &'static str,
}

/// 玩家的铁甲舰。
const OWN: Hull = Hull {
    x: 0,
    stern: -7,
    bow: -31,
    half: 3,
    plate: "iron_hull_riveted",
};
/// 正前方的铆接铁板靶船。
const AHEAD: Hull = Hull {
    x: 0,
    stern: -54,
    bow: -60,
    half: 4,
    plate: "iron_hull_riveted",
};
/// 右前方的焊接钢板靶船。
const ASIDE: Hull = Hull {
    x: 22,
    stern: -34,
    bow: -42,
    half: 3,
    plate: "steel_hull_welded",
};

pub(crate) fn naval(scene: &mut Scene<'_>) -> anyhow::Result<()> {
    clear(scene)?;
    own_ship(scene)?;
    target(scene, AHEAD)?;
    target(scene, ASIDE)?;
    // 船都出发了再搭码头，挨着的水泥才不会被当成船的一部分带走。
    pier(scene)
}

/// 先拿掉上一局的船（开出海区的也算），再把海灌满、海面以上清空。
fn clear(scene: &mut Scene<'_>) -> anyhow::Result<()> {
    let ([x0, z0], [x1, z1]) = SEA;
    let [lx, _, lz] = at(x0 - 100, 0, z0 - 100);
    let [hx, _, hz] = at(x1 + 100, 0, z1 + 100);
    scene.scrap_craft([lx, lz], [hx, hz])?;
    fill(scene, x0..=x1, 1 - DEEP..=0, z0..=z1, "water")?;
    fill(scene, x0..=x1, 1..=11, z0..=z1, "air")
}

fn pier(scene: &mut Scene<'_>) -> anyhow::Result<()> {
    fill(scene, -6..=9, PIER + 1..=9, -3..=6, "air")?;
    fill(scene, -6..=9, 0..=PIER, -3..=6, "concrete")?;
    // 栈桥只有一层面板，接到尾甲板后沿。
    fill(scene, -1..=1, PIER..=PIER, -4..=-4, "concrete")?;
    let [x, z] = RESET_PAD;
    scene.put(at(x, PIER, z), "cloth_red")
}

/// 船摆下时比海面低几层，和浮住以后差不多，免得一进场就从半空砸下来。
const SUNK: i32 = 1;

/// 船上一格的世界坐标，`y` 从船底算起。
fn aboard(x: i32, y: i32, z: i32) -> [mw_world::Coord; 3] {
    at(x, y - SUNK, z)
}

/// 甲板那一层。
const DECK: i32 = 4;

/// 船壳：平底、三层舷墙、一层甲板，舱里是空气。
fn shell(scene: &mut Scene<'_>, hull: Hull) -> anyhow::Result<()> {
    let Hull {
        x,
        stern,
        bow,
        half,
        plate,
    } = hull;
    let along = format!("{plate}:z");
    let across = format!("{plate}:x");
    for z in bow..=stern {
        // 船头收两格。
        let half = half - (bow + 2 - z).max(0);
        for dx in -half..=half {
            let side = dx.abs() == half;
            let end = z == bow || z == stern || (dx.abs() > half - 1);
            scene.put(aboard(x + dx, 0, z), &along)?;
            for y in 1..DECK {
                let name = match (side, end) {
                    (true, _) => along.as_str(),
                    (false, true) => across.as_str(),
                    _ => "air",
                };
                scene.put(aboard(x + dx, y, z), name)?;
            }
            scene.put(aboard(x + dx, DECK, z), "planks")?;
        }
    }
    Ok(())
}

/// 座圈嵌在甲板里，装填位在它下面的舱里，炮管高一层朝 `dz` 伸出去。
/// 炮位压得低，最大俯角也打得到靶船的水线。
fn turret(scene: &mut Scene<'_>, z: i32, ring: &str, barrels: i32, dz: i32) -> anyhow::Result<()> {
    scene.put(aboard(0, DECK - 1, z), "gun_loader")?;
    scene.put(aboard(0, DECK, z), ring)?;
    for k in 1..=barrels {
        scene.put(aboard(0, DECK + 1, z + dz * k), "gun_barrel")?;
    }
    Ok(())
}

fn own_ship(scene: &mut Scene<'_>) -> anyhow::Result<()> {
    shell(scene, OWN)?;
    // 舱尾两排发动机，尾后三个螺旋桨和舵，上面盖一块尾甲板接栈桥。
    fill(scene, -1..=1, 0..=0, -9..=-8, "vehicle_engine:south")?;
    for x in [-2, 0, 2] {
        scene.put(aboard(x, 0, -6), "vehicle_propeller:south")?;
        scene.put(aboard(x, 1, -6), "planks")?;
        fill(scene, x..=x, -1..=0, -5..=-5, "vehicle_fin:south")?;
    }
    fill(scene, -1..=1, DECK - 1..=DECK - 1, -6..=-5, "planks")?;
    turret(scene, -27, "gun_ring_heavy", 5, -1)?;
    turret(scene, -16, "gun_ring_light", 3, 1)?;
    let core = aboard(0, DECK + 1, -9);
    scene.put(core, "vehicle_core:south")?;
    scene.launch_craft(core)?;
    Ok(())
}

/// 靶船：同样的船壳，舱底压铁，进水就沉。驾驶座在甲板中间。
fn target(scene: &mut Scene<'_>, hull: Hull) -> anyhow::Result<()> {
    shell(scene, hull)?;
    let Hull { x, stern, bow, .. } = hull;
    fill(
        scene,
        x - 1..=x + 1,
        0..=0,
        bow + 2..=stern - 2,
        "iron_block",
    )?;
    let core = aboard(x, DECK + 1, (stern + bow) / 2);
    scene.put(core, "vehicle_core:south")?;
    scene.launch_craft(core)?;
    Ok(())
}
