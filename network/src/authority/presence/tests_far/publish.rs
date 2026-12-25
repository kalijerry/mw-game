//! 远处的玩家互见、区块订阅和生物同步，和原点一样。
use super::places;
use super::rig::{site, ticket, ME, YOU};
use crate::sync::{part_encode_request, PartClient, PartStatus};
use anyhow::{anyhow, Result};
use mw_world::{coord, ChunkPos, Coord};

/// 两人进服，对方走两步；返回我看到的对方本地位置。
fn meet(at: Coord) -> Result<Vec<(u64, [f64; 3])>> {
    let mut site = site(at, &[])?;
    site.join(ME)?;
    site.join(YOU)?;
    site.step(YOU, [1.75, 1.0, 1.5])?;
    site.step(YOU, [1.75, 1.0, 2.0])?;
    let reply = site.step(ME, [1.5, 1.0, 1.25])?;
    let seen = reply.players.iter();
    Ok(seen.map(|p| (p.id, site.local(p.pose.feet))).collect())
}

#[test]
fn players_see_each_other_at_the_same_offsets() -> Result<()> {
    for at in places() {
        assert_eq!(meet(at)?, vec![(2, [1.75, 1.0, 2.0])], "区块 {at}");
    }
    Ok(())
}

#[test]
fn chunk_subscriptions_follow_the_player() -> Result<()> {
    for at in places() {
        let mut site = site(at, &[])?;
        site.st.grants.set_view_radius([2, 1]);
        site.join(ME)?;
        let home = site.home;
        let held = |x: i32| {
            let pos = ChunkPos::new(home.x + coord(x), 0, home.z);
            site.st.grants.subscription(ME, pos).is_some()
        };
        let seen = [-3, -2, 0, 2, 3].map(held);
        assert_eq!(seen, [false, true, true, true, false], "区块 {at}");
    }
    Ok(())
}

/// 在本地 `(2.5, 1, 3.25)` 放一只生物，走分区流取回来。返回它相对本地原点的毫米坐标。
fn creature(at: Coord) -> Result<Vec<[Coord; 3]>> {
    let mut site = site(at, &[])?;
    site.join(ME)?;
    let home = site.home;
    // 32 位时两百万格的毫米数是 20 亿，还装得下。
    let origin = site.origin.map(|v| v * 1000);
    let mm = [2500, 1000, 3250];
    let pos = std::array::from_fn(|i| origin[i] + mm[i]);
    // 单测场景没有区块发布，生物域的装载要自己补上。
    site.st.wildlife.load(home);
    site.st.wildlife.spawn_actor_for_test("base:wanderer", pos);
    let mut client = PartClient::new(&Default::default());
    let req = client.request(&[home]);
    let raw = part_encode_request(&ticket(ME), req.have_table, &req.items);
    let st = &mut site.st;
    let reply =
        st.dim
            .wildlife
            .stream_reply_for_test(&st.grants, ticket(ME), raw[36..].to_vec())?;
    let report = client.apply(&req, &reply).map_err(|e| anyhow!("{e:?}"))?;
    assert!(report.no_access.is_empty());
    let parts = crate::sync::part_decode_reply(&reply, &[home]).map_err(|e| anyhow!("{e:?}"))?;
    assert_eq!(parts.chunks[0].status, PartStatus::Complete);
    let actors = client.mirror().iter();
    Ok(actors
        .map(|(_, t)| std::array::from_fn(|i| t.pose.pos_mm[i] - origin[i]))
        .collect())
}

#[test]
fn creature_sync_matches_the_origin() -> Result<()> {
    for at in places() {
        assert_eq!(creature(at)?, vec![[2500, 1000, 3250]], "区块 {at}");
    }
    Ok(())
}
