//! 远处进服、落在世界出生点、走动撞墙、离开再回来，和原点一样。
use super::places;
use super::rig::{site, ME};
use anyhow::Result;
use mw_world::Coord;

/// 进服后沿 `+x` 走向 `x = 5` 的两格高墙，再退出重进。返回依次被承认的本地脚底位置。
fn visit(at: Coord) -> Result<Vec<[f64; 3]>> {
    let mut site = site(at, &[[5, 1, 1], [5, 2, 1]])?;
    let mut seen = vec![site.join(ME)?];
    for x in [1.75, 2.0, 2.25, 2.5, 6.5] {
        let reply = site.step(ME, [x, 1.0, 1.5])?;
        seen.push(site.local(reply.pose.feet));
    }
    // 垂直于行走方向再走一步，离开前停在这里。
    let reply = site.step(ME, [2.5, 1.0, 2.0])?;
    seen.push(site.local(reply.pose.feet));
    site.leave(ME)?;
    seen.push(site.join(ME)?);
    Ok(seen)
}

#[test]
fn joining_walking_and_rejoining_match_the_origin() -> Result<()> {
    // 出生点记的地面是本地 (1, 0, 1)，脚底就在它上面一格的中心；最后一步要穿墙，不认。
    let expected = vec![
        [1.5, 1.0, 1.5],
        [1.75, 1.0, 1.5],
        [2.0, 1.0, 1.5],
        [2.25, 1.0, 1.5],
        [2.5, 1.0, 1.5],
        [2.5, 1.0, 1.5],
        [2.5, 1.0, 2.0],
        [2.5, 1.0, 2.0],
    ];
    for at in places() {
        assert_eq!(visit(at)?, expected, "区块 {at}");
    }
    Ok(())
}

#[test]
fn without_a_world_spawn_the_player_still_lands_on_granted_ground() -> Result<()> {
    for at in places() {
        let mut site = site(at, &[])?;
        site.st.server.spawn = None;
        let [x, y, z] = site.join(ME)?;
        // 挑哪一格按离世界原点远近，两头选到的角不同；都得在出生区块的地面上。
        assert_eq!(y, 1.0, "区块 {at}");
        assert!((0.0..16.0).contains(&x) && (0.0..16.0).contains(&z));
    }
    Ok(())
}
