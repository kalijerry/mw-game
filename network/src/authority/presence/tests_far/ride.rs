//! 远处登上会转的大环、站着随它走、再下来，和原点一样。
use super::places;
use super::rig::{site, ME};
use crate::authority::{Aboard, PlayerPose};
use anyhow::Result;
use mw_motion::{Drive, Quat, Seat};
use mw_ring::{RingShape, Zone};
use mw_space::Grid;
use mw_space_walk::Ring;
use mw_world::Coord;

struct Seen {
    /// 登环后与过两秒后相对落点的位移。
    boarded: [f64; 3],
    carried: [f64; 3],
    /// 在环自己坐标里的脚底。
    held: [f32; 3],
    /// 下环后的本地位置。
    down: [f64; 3],
}

fn ride(at: Coord) -> Result<Seen> {
    let mut site = site(at, &[])?;
    site.join(ME)?;
    let stood = site.world([1.5, 1.0, 1.5]);
    // 环上挑一段外甲板，摆成它正好在脚下、甲板朝上。
    let shape = RingShape::legacy();
    let s = (0..80).find(|&s| {
        let outer = |d| shape.zone(f64::from(s + d)) == Zone::Outer;
        [-2, 0, 2].into_iter().all(outer)
    });
    let start = [0.5, 2.0, s.unwrap() as f32 + 0.5];
    let wide = start.map(f64::from);
    let grid = Grid::Ring(shape);
    let up = grid.axes(wide)[1];
    let turn = Quat::about([0.0, 0.0, 1.0], up[0].atan2(up[1]));
    let anchor = turn.apply(grid.bend(wide));
    let seat = Seat {
        at: std::array::from_fn(|i| stood[i] - anchor[i]),
        turn,
    };
    let drive = Drive::steady(0, 0.0, 1.0 / 120.0);
    let space = site.st.decks.add_ring(Ring { seat, drive }, &[]);
    let aboard = Aboard {
        space,
        feet: start,
        ..Default::default()
    };
    let claim = PlayerPose {
        // 自报的主世界坐标不该有任何作用。
        feet: [9999.0; 3],
        aboard: Some(aboard),
        ..Default::default()
    };
    let first = site.report(ME, claim)?.pose;
    site.wait(2000)?;
    let later = site.report(ME, claim)?.pose;
    let held = later.aboard.expect("还在环上").feet;
    let off = |p: PlayerPose| std::array::from_fn(|i| p.feet[i] - stood[i]);
    let down = site.step(ME, [1.5, 1.0, 1.5])?.pose;
    Ok(Seen {
        boarded: off(first),
        carried: off(later),
        held,
        down: site.local(down.feet),
    })
}

#[test]
fn riding_a_turning_ring_matches_the_origin() -> Result<()> {
    let near = ride(places()[0])?;
    // 刚登环就在原地，两秒后被环带走了一段。
    let moved = |d: [f64; 3]| d.iter().map(|v| v * v).sum::<f64>().sqrt();
    assert!(moved(near.boarded) < 0.1, "{:?}", near.boarded);
    assert!(moved(near.carried) > 0.1, "{:?}", near.carried);
    for at in &places()[1..] {
        let far = ride(*at)?;
        // 环上位置由双精度合成，一千亿格处一个末位约 1.5e-5 格。
        for (a, b) in [
            (near.boarded, far.boarded),
            (near.carried, far.carried),
            (near.down, far.down),
        ] {
            let off = (0..3).map(|i| (a[i] - b[i]).abs()).fold(0., f64::max);
            assert!(off <= 1e-4, "区块 {at}: {a:?} {b:?}");
        }
        assert_eq!(near.held, far.held, "区块 {at}");
    }
    Ok(())
}
