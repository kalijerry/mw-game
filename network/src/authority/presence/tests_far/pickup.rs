//! 远处的掉落物落地后能捡进背包，够不着的捡不起来，和原点一样。
use super::build::{enlist, run};
use super::places;
use super::rig::{site, Site, ME};
use crate::authority::command::AuthorityCommand;
use anyhow::Result;
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_mod_player::Mode;
use mw_runtime::RawCmd;
use mw_world::Coord;

/// 在本地位置（毫米）丢 `count` 块石头，横向带一点初速度。
fn toss(site: &mut Site, local_mm: [i64; 3], op: u64, count: u32) -> Result<()> {
    let rev = site.st.world.revision(DROPS_ID).unwrap();
    let [x, y, z]: [i128; 3] =
        std::array::from_fn(|i| site.origin[i] as i128 * 1000 + i128::from(local_mm[i]));
    let sent = site.st.world.submit(RawCmd {
        target: DROPS_ID.into(),
        // 不用玩家自己的编号，免得和拾取命令的操作号撞上。
        player: 99,
        op,
        expected_revision: rev,
        payload: format!("spawn {x} {y} {z} 250 0 0 1 {count} 0").into_bytes(),
    });
    sent.unwrap();
    site.wait(50)
}

/// 地上每一堆：编号、本地位置、件数。
fn piles(site: &Site) -> Vec<(u64, [f64; 3], u32)> {
    let snap = site.st.world.snapshot_of::<DropsSnapshot>(DROPS_ID);
    let snap = snap.unwrap().1;
    let all = snap.drops.iter();
    all.map(|d| (d.id, site.local(d.pos), d.count)).collect()
}

/// 落点、两次捡成没成、地上剩下的件数、背包里的件数。
type Gathered = (Vec<[f64; 3]>, Vec<bool>, Vec<u32>, u32);

/// 近处和远处各丢一堆，落地后都去捡。
fn gather(at: Coord) -> Result<Gathered> {
    let mut site = site(at, &[])?;
    enlist(&mut site, Mode::Survival);
    site.join(ME)?;
    toss(&mut site, [3_000, 1_900, 1_500], 1, 5)?;
    toss(&mut site, [12_000, 1_900, 1_500], 2, 7)?;
    // 分几次等，中间照常报位置，免得租约到期。
    for _ in 0..10 {
        site.step(ME, [1.5, 1.0, 1.5])?;
    }
    let landed = piles(&site);
    let done = landed
        .iter()
        .zip(1..)
        .map(|(&(drop_id, ..), op)| {
            let cmd = AuthorityCommand::Pickup {
                drop_id,
                expect_drop_rev: 0,
            };
            run(&mut site, op, &cmd)
        })
        .collect();
    site.wait(50)?;
    let left = piles(&site).into_iter().map(|p| p.2).collect();
    let core = site.st.players.core(ME).unwrap();
    let bag = core
        .active()
        .inv
        .slots()
        .iter()
        .flatten()
        .map(|s| s.count)
        .sum();
    Ok((landed.into_iter().map(|p| p.1).collect(), done, left, bag))
}

#[test]
fn picking_up_drops_matches_the_origin() -> Result<()> {
    let (home, done, left, bag) = gather(places()[0])?;
    // 半径八分之一格，停在 y = 1 的地面上；第二堆离眼睛十格多，捡不起来。
    assert!(home.iter().all(|p| p[1] == 1.125), "{home:?}");
    assert_eq!((done, left, bag), (vec![true, false], vec![7], 5));
    for at in places() {
        let (there, done, left, bag) = gather(at)?;
        assert_eq!(
            (done, left, bag),
            (vec![true, false], vec![7], 5),
            "区块 {at}"
        );
        for (a, b) in there.iter().zip(&home) {
            for i in 0..3 {
                // 一千亿格处双精度的间隔约 1.5e-5 格，几百步累加后仍不到千分之几格。
                assert!((a[i] - b[i]).abs() < 5e-3, "区块 {at}：{a:?} {b:?}");
            }
        }
    }
    Ok(())
}
