//! 大环上挖放的细则：同块不扣料，挖下的东西过一会儿才能捡。
use super::*;

fn bag(site: &Site, key: &str) -> u32 {
    let players = &site.rig.st.players;
    let id = players.registry().id(key).unwrap();
    players.core(ME).unwrap().survival.inv.count(id)
}

#[test]
fn placing_where_the_same_block_already_stands_consumes_nothing() -> Result<()> {
    let mut site = Site::new(&[[2, 0, 0], [2, 1, 0]])?;
    assert!(site.rig.ride([0.0; 3])?);
    site.rig.st.players.give(ME, "stone", 3, 0)?;
    assert!(site.edit([2, 0, 0], 0, true).is_err());
    assert_eq!(bag(&site, "stone"), 3);
    assert_eq!(site.block([2, 1, 0]), STONE);
    Ok(())
}

#[test]
fn a_block_dug_off_the_ring_can_only_be_picked_up_after_400_ms() -> Result<()> {
    let mut site = Site::new(&[[2, -1, 0], [1, -1, 0], [0, -1, 0]])?;
    assert!(site.rig.ride([0.0; 3])?);
    // 贴着甲板放一只箱子再挖掉，掉落就在走得到的地上。
    site.rig.st.players.give(ME, "chest", 1, 0)?;
    assert_eq!(site.edit([2, -1, 0], 0, true), Ok(()));
    site.rig.wait(400);
    assert!(site.rig.ride([0.0; 3])?);
    let dig = AuthorityCommand::Deck(DeckEdit {
        space: site.rig.space,
        pos: site.at([2, 0, 0]),
        face: TOP,
        put: None,
    });
    assert_eq!(site.send(&dig), Ok(()));
    assert_eq!(bag(&site, "chest"), 0, "空包也不直接进背包");

    let drops = |site: &Site| {
        let world = &site.rig.st.world;
        let snap = world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
        snap.drops.clone()
    };
    let lying = drops(&site);
    assert_eq!(lying.len(), 1);
    assert_eq!(lying[0].count, 1);
    let delay = lying[0].delay;
    assert!(delay > 0.35 && delay <= 0.4 + 1e-4, "{delay}");
    let take = AuthorityCommand::Pickup {
        drop_id: lying[0].id,
        expect_drop_rev: 0,
    };
    assert!(site.send(&take).is_err(), "延迟期内捡不起来");

    site.rig.wait(500);
    // 挖掉的那格空了，走过去捡。
    assert!(site.rig.ride([2.0, 0.0, 0.0])?);
    assert_eq!(site.send(&take), Ok(()));
    assert_eq!(bag(&site, "chest"), 1);
    assert!(drops(&site).is_empty());
    Ok(())
}
