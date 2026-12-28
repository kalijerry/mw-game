//! 圣所之门：物品放下就是圣所门面，走进去开打，死在里面回主世界且首领进度不丢。

use super::rig::Rig;
use anyhow::Result;
use mw_coord::Coord;
use mw_mainline::{BLOCK_SANCTUM_PORTAL, VOID_SANCTUM_DIM};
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
    let _ = rig.save_and_close()?;
    Ok(())
}
