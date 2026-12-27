//! 在午夜露天场地用真实指令切换难度，同步检查生物通道与战斗域。
use super::{mob_next_to_player, rig, struck_state, Rig};
use anyhow::Result;
use mw_mod_combat::host::{
    HOUND_KIND, MOB_ARCHER_KIND, MOB_BLINKER_KIND, MOB_SHOCKER_KIND, MOB_WANDERER_KIND,
};
use mw_network::Mode;

async fn difficulty(r: &Rig, level: &str) -> Result<()> {
    r.client
        .submit_server_command(Mode::Tcp, r.next(), &format!("/difficulty {level}"))
        .await?;
    Ok(())
}

#[tokio::test]
async fn peaceful_blocks_natural_and_command_hostiles_but_allows_neutrals() -> Result<()> {
    let r = rig(Some(struck_state()), true).await?;
    r.join().await?;
    difficulty(&r, "peaceful").await?;
    r.tick(10)?;
    assert!(r.mobs().await?.is_empty(), "第五秒的游荡怪被拦截");
    let combat = r.combat()?;
    assert!(combat.view().spawn_counter >= 1, "未卡住中立生物的生成序列");
    assert!(combat
        .view()
        .enemies
        .values()
        .all(|m| m.kind == MOB_BLINKER_KIND));
    for kind in [MOB_WANDERER_KIND, MOB_ARCHER_KIND, MOB_SHOCKER_KIND] {
        let cmd = format!("/summon {kind}");
        assert!(r
            .client
            .submit_server_command(Mode::Tcp, r.next(), &cmd)
            .await
            .is_err());
    }
    for kind in [HOUND_KIND, MOB_BLINKER_KIND] {
        let cmd = format!("/summon {kind}");
        r.client
            .submit_server_command(Mode::Tcp, r.next(), &cmd)
            .await?;
    }
    Ok(())
}

#[tokio::test]
async fn peaceful_stops_attacks_in_place_and_switching_back_resumes_them() -> Result<()> {
    let r = rig(Some(struck_state()), true).await?;
    let id = mob_next_to_player(&r).await?;
    let previous = r.combat()?.view().enemies[&id].last_attack_ms;
    difficulty(&r, "peaceful").await?;
    r.tick(4)?;
    assert!(r.mobs().await?.iter().any(|m| m.id == id), "保留已有敌怪");
    assert_eq!(r.combat()?.view().enemies[&id].last_attack_ms, previous);
    difficulty(&r, "normal").await?;
    r.tick(4)?;
    assert!(r.combat()?.view().enemies[&id].last_attack_ms > previous);
    Ok(())
}
