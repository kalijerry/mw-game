//! 挖掘裂纹转发、节流主动推送与拒收规则的单元测试。
use super::*;
use crate::authority::{hash_ticket, PlayerMove, TerrainModule};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, NameTable};
use std::sync::Arc;

fn rig() -> Result<(AuthorityState, [u8; 32], [u8; 32])> {
    let origin = ChunkPos::new(0, 0, 0);
    let mut terrain = Chunk::default();
    terrain.set(LocalPos::new(0, 0, 0), BlockId(1));
    terrain.set(LocalPos::new(2, 1, 0), BlockId(1));
    terrain.set(LocalPos::new(3, 1, 0), BlockId(1));
    let names = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
    ]));
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new(
        (*names).clone(),
        [(origin, terrain)].into(),
    ));
    let world = modules.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    let (a, b) = ([10; 32], [11; 32]);
    for (ticket, id) in [(a, 1), (b, 2)] {
        st.grants
            .grant(hash_ticket(&ticket), PlayerId(id), 1, origin)?;
        let join = st.update_presence(&ticket, &DimScope::main(), PlayerMove::default())?;
        let input = PlayerMove {
            lease: join.lease,
            sequence: 1,
            pose: Some(join.pose),
        };
        st.update_presence(&ticket, &DimScope::main(), input)?;
    }
    Ok((st, a, b))
}

#[test]
fn dig_list_goes_out_on_change_repeats_and_clears() {
    let mut told = Told::default();
    let mark = vec![(
        2,
        DigMark {
            space: None,
            cell: [3, 1, 0],
            stage: 4,
        },
    )];
    assert_eq!(told.news(Vec::new(), 10), None);
    assert_eq!(told.news(mark.clone(), 20), Some(mark.clone()));
    assert_eq!(told.news(mark.clone(), 90), None);
    assert_eq!(told.news(mark.clone(), 90 + REPEAT_MS), Some(mark.clone()));
    assert_eq!(told.news(Vec::new(), 3000), Some(Vec::new()));
    assert_eq!(told.news(Vec::new(), 9000), None);
}

#[test]
fn authority_relays_dig_stages_throttles_pushes_and_rejects_bad_targets() -> Result<()> {
    let (mut st, a, _) = rig()?;
    let rx = st.subscribe_players(a, DimScope::main())?;
    let seq0 = rx.borrow().0;
    let now = st.started.elapsed().as_millis() as u64;
    let seen = st.visible(PlayerId(1), &a);
    let stone = DigMark {
        space: None,
        cell: [3, 1, 0],
        stage: 2,
    };
    let deeper = DigMark { stage: 7, ..stone };

    // 起挖立刻主动推送一次。
    st.record_dig(PlayerId(2), Some(Some(stone)), now);
    assert_eq!(st.dig_news(PlayerId(1), &a, &seen), Some(vec![(2, stone)]));
    assert_eq!(st.dig_news(PlayerId(1), &a, &seen), None);
    assert_eq!(rx.borrow().0, seq0 + 1);

    // 冷却窗口内高频翻转阶段不触发额外主动推送，但最新状态已记录。
    st.record_dig(PlayerId(2), Some(Some(deeper)), now + 10);
    st.record_dig(PlayerId(2), Some(Some(stone)), now + 20);
    st.record_dig(PlayerId(2), Some(Some(deeper)), now + 30);
    assert_eq!(rx.borrow().0, seq0 + 1, "冷却内不应重复推送");
    assert_eq!(st.dig_news(PlayerId(1), &a, &seen), Some(vec![(2, deeper)]));

    // 超过冷却窗口后再次变化（与上次已推送的 stone 不同）会触发推送。
    let mid = DigMark { stage: 5, ..stone };
    st.record_dig(PlayerId(2), Some(Some(mid)), now + DIG_PUSH_COOLDOWN_MS);
    assert_eq!(rx.borrow().0, seq0 + 2);

    // 过远、空气、未知附着空间均被拒收并立即触发清除推送。
    for bad in [
        DigMark {
            cell: [500, 1, 0],
            ..deeper
        },
        DigMark {
            cell: [4, 5, 0],
            ..deeper
        },
        DigMark {
            space: Some(99),
            ..deeper
        },
    ] {
        let seq_before = rx.borrow().0;
        st.record_dig(PlayerId(2), Some(Some(deeper)), now + 200);
        st.record_dig(PlayerId(2), Some(Some(bad)), now + 205);
        assert!(rx.borrow().0 >= seq_before + 1, "停挖/拒收立即推送");
        assert!(st.dig_list_at(&a, &seen, now + 205).is_empty());
    }

    // 超时自动失效。
    st.record_dig(PlayerId(2), Some(Some(deeper)), now + 350);
    assert_eq!(st.dig_list_at(&a, &seen, now + 350), vec![(2, deeper)]);
    assert!(st
        .dig_list_at(&a, &seen, now + 350 + DIG_STALE_MS)
        .is_empty());
    Ok(())
}
