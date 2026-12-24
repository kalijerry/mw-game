//! 实时权威服务端 `MWJ3` 状态检查与来源记录往返测试：
//! 默认拒收非房主查询；打开共享后能查到敌怪血量、冷却、目标及玩家挖放来源与时刻。

use super::{hurt::blast_rig, mob_next_to_player};
use anyhow::Result;
use mw_network::authority::AuthorityCommand;
use mw_network::Mode;
use mw_optrace::history::{ChangeCause, HistoryTarget};

#[tokio::test]
async fn inspect_round_trip_checks_auth_mob_state_and_block_history() -> Result<()> {
    let r = blast_rig().await?;
    let mob = mob_next_to_player(&r).await?;

    // 没开共享时，非房主查询返回 None。
    let denied = r
        .client
        .fetch_inspect(Mode::Tcp, HistoryTarget::Entity(mob))
        .await?;
    assert_eq!(denied, None, "未共享时非房主应被拒");

    // 房主始终可查（对应默认 solo_server=true 也是权威服务端），这里验证打开共享后往返。
    r.auth.share_inspect_records(true);
    let snap = r
        .client
        .fetch_inspect(Mode::Tcp, HistoryTarget::Entity(mob))
        .await?
        .expect("开启共享后应返回敌怪快照");
    let mob_info = snap.mob.expect("应带敌怪状态");
    assert_eq!(mob_info.id, mob);
    assert!(
        mob_info.hp.is_some() && mob_info.max_hp.is_some(),
        "{mob_info:?}"
    );
    assert!(mob_info.cooldown_left_ms.is_some(), "{mob_info:?}");

    use anyhow::Context;
    let mob_pos = r.mobs().await?[0].pos_mm;
    let place_pos = [
        mob_pos[0].div_euclid(1_000) + 1,
        9,
        mob_pos[2].div_euclid(1_000),
    ];
    let crater_pos = [place_pos[0], 8, place_pos[2]];
    r.give("tnt", 1).await.context("give tnt")?;
    r.give("torch", 1).await.context("give torch")?;
    r.select(0).await.context("select 0")?;
    let op = r.next();
    let place = AuthorityCommand::PlaceBlock {
        pos: place_pos,
        block: mw_mod_blast::CHARGE_BLOCK.to_owned(),
    };
    r.client
        .submit_command(Mode::Tcp, op, &place)
        .await
        .context("place tnt")?;
    let block_snap = r
        .client
        .fetch_inspect(Mode::Tcp, HistoryTarget::Block(place_pos))
        .await?
        .expect("应返回方块快照");
    assert_eq!(block_snap.target, HistoryTarget::Block(place_pos));
    assert!(
        block_snap.history.iter().any(|h| matches!(
            h.cause,
            ChangeCause::Player { op: rec_op, .. } if rec_op == op.0
        )),
        "未在改动来源中找到放置操作 #{}: {:?}",
        op.0,
        block_snap.history
    );

    // 点燃炸药并等待起爆，验证爆炸来源记录也可通过权威端查回。
    r.select(1).await?;
    r.cmd(AuthorityCommand::Interact { pos: place_pos }).await?;
    let mut saw_blast = false;
    for _ in 0..30 {
        r.tick(1)?;
        let mut found = false;
        for target_pos in [place_pos, crater_pos, [place_pos[0] + 1, 8, place_pos[2]]] {
            let after = r
                .client
                .fetch_inspect(Mode::Tcp, HistoryTarget::Block(target_pos))
                .await?
                .expect("应返回弹坑方块快照");
            if after
                .history
                .iter()
                .any(|h| matches!(h.cause, ChangeCause::Blast { .. }))
            {
                found = true;
                break;
            }
        }
        if found {
            saw_blast = true;
            break;
        }
    }
    assert!(saw_blast, "引爆后应在弹坑位置查到爆炸来源记录");
    Ok(())
}
