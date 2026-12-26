//! 独立示例模组 `lantern` 端到端集成测试（#4432）：
//! 安装 → 注册 → 合成 → 放置 → 多人并发 → 宿主拒绝回滚 → 保存 → 重启 → 卸载 → 恢复。

mod harness;
mod mod_pack;

use anyhow::{Context, Result};
use harness::{
    block_at, break_at, client_registry, make_save, select_slot, slot_of, start, use_at, FLOOR,
    PLACED,
};
use mod_pack::{lantern_pack, OverflowMode, PACK_ID, RECIPE_ID, SHRINE, SPRITE, TOKEN};
use mw_network::authority::{AuthorityCommand, ServerPacks};
use mw_network::Mode;
use mw_runtime::MissingPackPolicy;
use mw_session::OpId;
use mw_world::{BlockId, BlockPos, BlockRegistry};

#[tokio::test]
async fn custom_pack_full_lifecycle_tx_rollback_uninstall_and_recover() -> Result<()> {
    let home = tempfile::tempdir()?;
    let save_dir = home.path().join("save");
    make_save(&save_dir)?;
    let reg = client_registry();
    let shrine_id = reg.lookup(SHRINE).context("shrine id")?;
    let (packs, state) = lantern_pack();

    // 1. 安装与注册
    let (auth, a, b, srv) = start(home.path(), packs, MissingPackPolicy::Refuse).await?;
    assert!(auth.requirements().ordered_ids().contains(&PACK_ID));
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    mw_sandbox::append_tool_tail(&mut catalog).unwrap();
    lantern_pack().0.append_items(&mut catalog).unwrap();
    let (items, _) = catalog.build().unwrap();

    // 2. 合成：给玩家 1 原石并经真实配方槽合成 `lantern:shrine`
    a.submit_server_command(Mode::Tcp, OpId(1), "/give cobble 4")
        .await?;
    a.submit_command(
        Mode::Tcp,
        OpId(2),
        &AuthorityCommand::FillGrid {
            recipe_id: RECIPE_ID.into(),
            dim: 2,
            mode: 0,
            containers: Vec::new(),
        },
    )
    .await?;
    a.submit_command(
        Mode::Tcp,
        OpId(3),
        &AuthorityCommand::Craft { dim: 2, mode: 0 },
    )
    .await?;
    a.submit_command(Mode::Tcp, OpId(4), &AuthorityCommand::GridClear)
        .await?;
    let shrine_slot = slot_of(&a, SHRINE, &items)
        .await?
        .context("crafted lantern:shrine missing from inventory")?;

    // 3. 放置：命名空间物品 `lantern:shrine` 直接放置成同名方块
    select_slot(&a, 5, shrine_slot).await?;
    a.submit_command(Mode::Tcp, OpId(6), &use_at(FLOOR, 2))
        .await?;
    assert_eq!(block_at(&a, 1, &reg, PLACED).await?, shrine_id);

    // 4. 多人并发操作：use / attack / tend / step 并发推进，账本无丢失无悬空事务
    let (_, summoned) = a
        .submit_server_command(Mode::Tcp, OpId(7), &format!("/summon {SPRITE} 2.5 1 2.5"))
        .await?;
    let sprite_id: u64 = summoned
        .message
        .strip_prefix("summoned ")
        .context("summon reply")?
        .parse()?;
    let atk = AuthorityCommand::Attack {
        actor_id: sprite_id,
        seen: None,
        at_ms: 0,
    };
    let tend = AuthorityCommand::TendAnimal {
        actor_id: sprite_id,
    };
    let use_shrine = use_at(PLACED, 4);
    let (r_use, r_atk, r_tend) = tokio::join!(
        a.submit_command(Mode::Tcp, OpId(8), &use_shrine),
        b.submit_command(Mode::Tcp, OpId(1), &atk),
        b.submit_command(Mode::Tcp, OpId(2), &tend),
    );
    r_use?;
    r_atk?;
    r_tend?;
    auth.tick()?;
    {
        let s = state.lock().unwrap();
        assert_eq!((s.uses, s.attacks, s.actor_uses, s.steps), (1, 1, 1, 1));
        assert_eq!((s.rollbacks, s.pending_len()), (0, 0));
    }

    // 5. 宿主拒绝回滚：Consumed（use/break/attack）、step 与 Ignored 均须自动回滚
    for _ in 0..10 {
        auth.tick()?;
    }
    let before = {
        let s = state.lock().unwrap();
        (
            s.uses,
            s.breaks,
            s.attacks,
            s.steps,
            s.ignored_obs,
            s.rollbacks,
        )
    };
    state.lock().unwrap().overflow = OverflowMode::UseBlock;
    assert!(a
        .submit_command(Mode::Tcp, OpId(9), &use_at(PLACED, 4))
        .await
        .is_err());
    state.lock().unwrap().overflow = OverflowMode::BreakBlock;
    assert!(a
        .submit_command(Mode::Tcp, OpId(10), &break_at(PLACED))
        .await
        .is_err());
    assert_eq!(
        block_at(&a, 2, &reg, PLACED).await?,
        shrine_id,
        "拒绝后方块仍在"
    );
    state.lock().unwrap().overflow = OverflowMode::AttackActor;
    assert!(b.submit_command(Mode::Tcp, OpId(3), &atk).await.is_err());
    state.lock().unwrap().overflow = OverflowMode::StepAt(BlockPos::new(1, 1, 1));
    auth.tick()?;
    state.lock().unwrap().overflow = OverflowMode::None;

    // Ignored 路径：手持不可放置的 lantern:token 右键无遮挡的 base:stone，默认规则拒绝
    let before_ignored = state.lock().unwrap().ignored_entered;
    a.submit_server_command(Mode::Tcp, OpId(11), &format!("/give {TOKEN} 1"))
        .await?;
    let tok_slot = slot_of(&a, TOKEN, &items).await?.context("token slot")?;
    select_slot(&a, 12, tok_slot).await?;
    assert!(a
        .submit_command(Mode::Tcp, OpId(13), &use_at([0, 0, 2], 2))
        .await
        .is_err());
    {
        let s = state.lock().unwrap();
        assert_eq!(
            s.ignored_entered,
            before_ignored + 1,
            "Ignored 回调须已触发"
        );
        assert_eq!(s.uses, before.0);
        assert_eq!(s.breaks, before.1);
        assert_eq!(s.attacks, before.2);
        assert_eq!(s.steps, before.3);
        assert_eq!(s.ignored_obs, before.4);
        assert_eq!(s.rollbacks, before.5 + 5);
        assert_eq!(s.pending_len(), 0);
    }

    // 6. 保存与 7. 带包重启
    auth.save_at_boundary(&save_dir)?;
    srv.abort();
    drop((auth, a, b));

    let (packs2, state2) = lantern_pack();
    let (auth, a, _, srv) = start(home.path(), packs2, MissingPackPolicy::Refuse).await?;
    assert_eq!(block_at(&a, 1, &reg, PLACED).await?, shrine_id);
    a.submit_command(Mode::Tcp, OpId(14), &use_at(PLACED, 4))
        .await?;
    assert_eq!(state2.lock().unwrap().uses, 1);
    auth.save_at_boundary(&save_dir)?;
    srv.abort();
    drop((auth, a));

    // 8. 卸载（KeepDormant）
    let (auth, _, _, srv) = start(
        home.path(),
        ServerPacks::default(),
        MissingPackPolicy::KeepDormant,
    )
    .await?;
    assert!(auth.dormant_packs().iter().any(|id| id == PACK_ID));
    assert!(!auth.requirements().ordered_ids().contains(&PACK_ID));
    auth.save_at_boundary(&save_dir)?;
    srv.abort();
    drop(auth);

    // 9. 重装恢复：退出休眠，方块完好并可正常使用/破坏
    let (packs3, state3) = lantern_pack();
    let (auth, a, _, srv) = start(home.path(), packs3, MissingPackPolicy::Refuse).await?;
    assert!(!auth.dormant_packs().iter().any(|id| id == PACK_ID));
    assert!(auth.requirements().ordered_ids().contains(&PACK_ID));
    assert_eq!(block_at(&a, 1, &reg, PLACED).await?, shrine_id);
    a.submit_command(Mode::Tcp, OpId(15), &use_at(PLACED, 4))
        .await?;
    a.submit_command(Mode::Tcp, OpId(16), &break_at(PLACED))
        .await?;
    assert_eq!(block_at(&a, 2, &reg, PLACED).await?, BlockId(0));
    {
        let s = state3.lock().unwrap();
        assert_eq!((s.uses, s.breaks, s.rollbacks), (1, 1, 0));
    }
    srv.abort();
    Ok(())
}
