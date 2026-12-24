//! 大场面爆炸：炸到一半退出再进来、深水旁的坑。
use super::misc_blast_kit::{add, cells, charges, holes, is, put, site, Cell};
use super::misc_flat::{flat, wide};
use crate::World;
use mw_net_glue::Stepper;

/// 7×7×7 的炸药堆，拉杆挨着一面点着。
fn lay(b: &mut Stepper, p: Cell) -> Vec<Cell> {
    let laid: Vec<Cell> = cells(-3..=3, -3..=3, -3..=3).map(|d| add(p, d)).collect();
    for &c in &laid {
        put(b, c, "base:tnt");
    }
    b.beats(2).unwrap();
    put(b, add(p, [-4, 0, 0]), "base:lever_on");
    laid
}

fn crater(b: &mut Stepper, p: Cell) -> Vec<Cell> {
    b.beats(300).unwrap();
    holes(b, p)
}

/// 炸到一半退出，再进来时接着炸完，坑和没退出过的一样。
#[test]
fn quitting_mid_blast_and_coming_back_digs_the_same_crater() {
    let p = [20, -6, 20];
    let whole = {
        let mut w = flat(5);
        let b = &mut w.bench;
        site(b, p);
        lay(b, p);
        crater(b, p)
    };
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = flat(5);
    site(&mut b, p);
    let laid = lay(&mut b, p);
    b.beats_until("炸到中心", 300, |b| is(b, p, "base:air"))
        .unwrap();
    assert!(charges(&b, &laid) > 0, "还没炸完就存档");
    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, wide()).unwrap();
    site(&mut b, p);
    assert!(crater(&mut b, p) == whole);
}

/// 水池旁边炸坑：水面以下灌满，水面以上不进水，支撑没了的火把掉下来。
#[test]
fn a_crater_beside_deep_water_fills_up() {
    let mut w = flat(5);
    let b = &mut w.bench;
    let surface = b.at(0, 0, 0).y;
    let p = [20, -3, 20];
    let sea = mw_worldgen::terrain::SEA_LEVEL as mw_world::Coord;
    let top = mw_world::delta(sea, b.at(p[0], p[1], p[2]).y);
    site(b, p);
    for d in cells(-12..=-5, -6..=top, -8..=7) {
        put(b, add(p, d), "base:water");
    }
    let torch = add(p, [0, 4, 0]);
    put(b, torch, "base:torch_floor");
    lay(b, p);
    b.beats(400).unwrap();
    holes(b, p);
    for d in cells(-4..=12, -12..=top, -12..=12) {
        let [x, y, z] = add(p, d);
        let q = b.at(x, y, z);
        assert!(
            q.y > surface || b.game.block(q) != Some(mw_world::AIR),
            "水面以下还有干格：{d:?}"
        );
    }
    assert!(is(b, p, "base:water"), "坑心灌满");
    assert!(
        !is(b, add(p, [0, top + 1, 0]), "base:water"),
        "水面以上不进水"
    );
    assert!(!is(b, torch, "base:torch_floor"), "悬空的火把掉下来");
}
