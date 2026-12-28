//! 圣所之门：物品放下就是圣所门面，走进去开打，死在里面回主世界且首领进度不丢。
//! 场地里首领不会钻进掩体，玩家掉出去会死并回主世界。

use super::rig::Rig;
use anyhow::Result;
use mw_coord::Coord;
use mw_mainline::{
    void_sanctum_crystal_positions, BLOCK_SANCTUM_PORTAL, ENTITY_SANCTUM_WARDEN,
    ITEM_CRYSTAL_SWORD, VOID_ARENA_CENTER, VOID_SANCTUM_DIM,
};
use mw_network::authority::AuthorityCommand;

const GATE: &str = "sanctum_gate";

#[tokio::test]
async fn placed_gate_leads_to_the_warden_and_death_keeps_progress() -> Result<()> {
    let rig = Rig::create_and_start().await?;
    let start = rig.join().await?;
    let gate: [Coord; 3] = [
        start[0].floor() as Coord + 2,
        start[1].floor() as Coord,
        start[2].floor() as Coord,
    ];
    rig.give(GATE, 1).await?;
    rig.select_item(GATE).await?;
    rig.cmd(AuthorityCommand::PlaceBlock {
        pos: gate,
        block: BLOCK_SANCTUM_PORTAL.into(),
    })
    .await?;
    assert_eq!(rig.block_name_at(gate).await?, BLOCK_SANCTUM_PORTAL);
    assert_eq!(rig.count_item(GATE).await?, 0, "放下后扣掉一个");

    rig.use_block(gate, 2).await?;
    rig.join().await?;
    assert_eq!(rig.client.scope().dim.as_str(), VOID_SANCTUM_DIM);
    let before = rig.hud().await?.0;
    assert!(before.boss_active);
    assert_eq!(before.crystals_alive, 4);

    rig.srv("/kill").await?;
    rig.tick(2)?;
    rig.cmd(AuthorityCommand::Respawn).await?;
    rig.join().await?;
    assert_eq!(rig.client.scope().dim.as_str(), "base:overworld");
    assert_eq!(rig.block_name_at(gate).await?, BLOCK_SANCTUM_PORTAL);

    // 踏入冷却过后再进去，首领还在，没有重新生成。
    rig.tick(100)?;
    rig.use_block(gate, 2).await?;
    rig.join().await?;
    let again = rig.hud().await?.0;
    assert!(again.boss_active);
    assert_eq!(again.boss_hp, before.boss_hp);
    let dir = rig.save_dir();
    let _home = rig.save_and_close()?;
    let ledger = super::helpers::read_ledger_at(&dir)?;
    assert_eq!(ledger.death_count, 1, "通关页要数得出死过几次");
    Ok(())
}

async fn enter(rig: &Rig) -> Result<[Coord; 3]> {
    let start = rig.join().await?.map(|c| c.floor() as Coord);
    let gate = [start[0] + 2, start[1], start[2]];
    rig.setblock(gate, BLOCK_SANCTUM_PORTAL).await?;
    rig.use_block(gate, 2).await?;
    rig.join().await?;
    assert_eq!(rig.client.scope().dim.as_str(), VOID_SANCTUM_DIM);
    Ok(start)
}

#[tokio::test]
async fn warden_flies_while_shielded_and_lands_after_the_crystals_break() -> Result<()> {
    let rig = Rig::create_and_start().await?;
    enter(&rig).await?;
    wait(&rig, 15).await?;
    let flying = rig.find_actor([0, 65, 0], ENTITY_SANCTUM_WARDEN).await?;
    assert!(
        flying.pos_mm[1] > 68_000,
        "护盾在时应在空中：{:?}",
        flying.pos_mm
    );
    for cell in void_sanctum_crystal_positions(VOID_ARENA_CENTER) {
        rig.setblock(cell, "base:air").await?;
    }
    wait(&rig, 20).await?;
    let down = rig.find_actor([0, 65, 0], ENTITY_SANCTUM_WARDEN).await?;
    assert_eq!(down.pos_mm, [500, 65_000, 500], "破盾后应落在场中");
    wait(&rig, 35).await?;
    let again = rig.find_actor([0, 65, 0], ENTITY_SANCTUM_WARDEN).await?;
    assert!(
        again.pos_mm[1] > 66_000,
        "落地一阵后应重新起飞：{:?}",
        again.pos_mm
    );
    let _ = rig.save_and_close()?;
    Ok(())
}

#[tokio::test]
async fn falling_out_of_the_arena_kills_and_returns_home() -> Result<()> {
    let rig = Rig::create_and_start().await?;
    let start = enter(&rig).await?;
    rig.give(ITEM_CRYSTAL_SWORD, 1).await?;
    rig.tp([0, -60, 40]).await?;
    for _ in 0..40 {
        rig.keepalive().await?;
        rig.tick(4)?;
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    back_home_with_relic(rig, start).await
}

/// 重生后人在主世界，剑不在身上，出生点旁多了遗物箱（就是一个箱子）。
async fn back_home_with_relic(rig: Rig, start: [Coord; 3]) -> Result<()> {
    rig.cmd(AuthorityCommand::Respawn).await?;
    rig.join().await?;
    assert_eq!(rig.client.scope().dim.as_str(), "base:overworld");
    assert_eq!(rig.count_item(ITEM_CRYSTAL_SWORD).await?, 0);
    let mut relic = false;
    for x in -6..=6 {
        for y in -2..=4 {
            for z in -6..=6 {
                let pos = [start[0] + x, start[1] + y, start[2] + z];
                relic |= rig.block_name_at(pos).await? == "base:chest";
            }
        }
    }
    assert!(relic, "遗物箱应在主世界出生点旁");
    let _ = rig.save_and_close()?;
    Ok(())
}

#[tokio::test]
async fn leaving_clears_the_boss_bar_and_re_entry_starts_from_the_center() -> Result<()> {
    let rig = Rig::create_and_start().await?;
    enter(&rig).await?;
    wait(&rig, 4).await?;
    let walking = rig.find_actor([0, 65, 0], ENTITY_SANCTUM_WARDEN).await?;
    rig.srv("/kill").await?;
    rig.tick(2)?;
    rig.cmd(AuthorityCommand::Respawn).await?;
    rig.join().await?;
    assert!(!rig.hud().await?.0.boss_active, "回了主世界不再挂血条");
    // 没有玩家在场的几秒钟里场地照常结算。
    for _ in 0..60 {
        rig.tick(4)?;
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    rig.use_block(gate_beside(&rig).await?, 2).await?;
    rig.join().await?;
    let later = rig.find_actor([0, 65, 0], ENTITY_SANCTUM_WARDEN).await?;
    let off = [later.pos_mm[0] - 500, later.pos_mm[2] - 500];
    assert!(
        off.iter().all(|d| d.abs() < 3_000),
        "再进场时首领应回到中心附近：{:?} -> {:?}",
        walking.pos_mm,
        later.pos_mm
    );
    let _ = rig.save_and_close()?;
    Ok(())
}

#[tokio::test]
async fn an_iron_sword_alone_wins_in_a_few_landings() -> Result<()> {
    let rig = Rig::create_and_start().await?;
    enter(&rig).await?;
    // 创造模式只为让首领打不死测试角色；伤害和生存一样。两种模式的背包分开，先切再给。
    rig.srv("/gamemode creative").await?;
    rig.give("iron_sword", 1).await?;
    rig.select_item("iron_sword").await?;
    for cell in void_sanctum_crystal_positions(VOID_ARENA_CENTER) {
        rig.setblock(cell, "base:air").await?;
    }
    let (mut landings, mut down, mut hits) = (0, false, 0);
    for _ in 0..400 {
        if !rig.hud().await?.0.boss_active {
            break;
        }
        rig.keepalive().await?;
        let at = rig.find_actor([0, 65, 0], ENTITY_SANCTUM_WARDEN).await?;
        let grounded = at.pos_mm == [500, 65_000, 500];
        landings += u32::from(grounded && !down);
        down = grounded;
        if grounded {
            rig.tp([2, 65, 0]).await?;
            hits += u32::from(rig.attack(at.id).await.is_ok());
        }
        // 每 0.6 秒挥一下，比连点慢。
        rig.tick(12)?;
    }
    assert!(!rig.hud().await?.0.boss_active, "铁剑打不完：{hits} 击");
    assert!(landings <= 4, "要落地 {landings} 次，太久了");
    let _ = rig.save_and_close()?;
    Ok(())
}

async fn wait(rig: &Rig, steps: u32) -> Result<()> {
    for _ in 0..steps {
        rig.keepalive().await?;
        rig.tick(4)?;
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Ok(())
}

async fn gate_beside(rig: &Rig) -> Result<[Coord; 3]> {
    let start = rig.join().await?.map(|c| c.floor() as Coord);
    Ok([start[0] + 2, start[1], start[2]])
}
