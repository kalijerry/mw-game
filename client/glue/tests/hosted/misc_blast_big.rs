//! 大场面爆炸：炸到一半退出再进来、深水旁的坑。
use super::misc_blast_kit::{add, cells, charges, holes, is, put, site, Cell};
use super::misc_flat::{flat, wide};
use super::World;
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
