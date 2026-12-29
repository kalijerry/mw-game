//! 出生点恢复的静态精确授权边界与远端低姿位置保护回归测试。

use super::*;
use crate::authority::presence::SavedPresence;
use crate::authority::service::loader::Loader;
use crate::authority::{hash_ticket, Aboard, AuthorityGrants, PlayerMove, TerrainModule};
use crate::dimension::DimScope;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::PlayerId;
use mw_wire::MotionMode;
use mw_world::{BlockDef, BlockId, Chunk, LocalPos, NameTable, Registry};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::Arc;

fn stone_names() -> Arc<NameTable> {
    Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
    ]))
}

fn chunk_with(blocks: &[(u8, u8, u8)]) -> Chunk {
    let mut chunk = Chunk::default();
    for &(x, y, z) in blocks {
        chunk.set(LocalPos::new(x, y, z), BlockId(1));
    }
    chunk
}

fn build_saved_state(
    grants: AuthorityGrants,
    preloaded: BTreeMap<ChunkPos, Chunk>,
    disk: &[(ChunkPos, Chunk)],
) -> Result<(AuthorityState, tempfile::TempDir)> {
    let dir = tempfile::tempdir()?;
    let world_dir = dir.path().join("world");
    let mut reg = Registry::new();
    let _ = reg.register(BlockDef::solid("base:stone", 1));
    let meta = WorldMeta {
        spawn: Some([0, 12, 0]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create(&world_dir, &reg, meta)?;
    for (pos, chunk) in disk {
        store.put(*pos, chunk);
    }
    store.flush()?;
    drop(store);

    let names = stone_names();
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*names).clone(), preloaded));
    let mut st = AuthorityState::for_test(
        modules.build(WorldConfig::default()).unwrap(),
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    st.storage.save_dir = world_dir.clone();
    st.server.spawn = Some([0, 12, 0]);
    st.grants = grants;
    st.set_loader_for_test(Arc::new(Loader::open_dim(world_dir, None, false)?));
    Ok((st, dir))
}

fn regional_grants(ticket: [u8; 32]) -> Result<AuthorityGrants> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("access");
    let mut key = String::new();
    for b in hash_ticket(&ticket) {
        write!(key, "{b:02x}")?;
    }
    std::fs::write(
        &file,
        format!("revision 1\n{key} 1 1 0 0 0\nregion 1 edit -32 -8 -32 32 8 32\n"),
    )?;
    Ok(AuthorityGrants::from_access_file(&file)?.1)
}

fn saved_at(dim: &str, feet: [f64; 3], aboard: Option<Aboard>) -> SavedPresence {
    SavedPresence {
        version: 1,
        dim: dim.into(),
        time_ms: 0,
        seq_version: 1,
        feet,
        yaw: 0.0,
        pitch: 0.0,
        aboard,
        rel_vel: [0.0; 3],
        mode: MotionMode::Passive,
    }
}

#[test]
fn static_exact_grant_does_not_load_or_scan_unauthorized_chunks() -> Result<()> {
    let ticket_a = [51; 32];
    let ticket_b = [52; 32];
    let spawn_chunk = ChunkPos::new(0, 0, 0);
    let safe_col = ChunkPos::new(0, 4, 0);
    let side_chunk = ChunkPos::new(1, 0, 0);
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&ticket_a), PlayerId(1), 1, spawn_chunk)?;
    grants.grant(hash_ticket(&ticket_b), PlayerId(2), 1, safe_col)?;
    assert!(!grants.regional());

    let buried = Chunk::filled(BlockId(1));
    let safe = chunk_with(&[(0, 1, 0)]);
    let (mut st, _dir) = build_saved_state(
        grants,
        [(spawn_chunk, buried)].into(),
        &[(safe_col, safe.clone()), (side_chunk, safe.clone())],
    )?;

    prepare_landing(&mut st, &ticket_a);
    for denied in [safe_col, side_chunk] {
        assert!(!st.is_resident(denied), "越权加载了 {denied:?}");
        assert!(st.grants.authorize(&ticket_a, denied).is_none());
        assert!(!st.grants.in_use(denied));
    }
    assert!(find_spawn(&st, &ticket_a).is_err());

    // 即使未授权区块已被其他玩家挂入内存，find_spawn 也不得越权扫描。
    st.ensure_resident(safe_col)?;
    st.ensure_resident(side_chunk)?;
    assert!(find_spawn(&st, &ticket_a).is_err());
    assert_eq!(find_spawn(&st, &ticket_b)?, BlockPos::new(0, 66, 0));
    Ok(())
}

#[test]
fn distant_remembered_keeps_window_for_standing_crouch_and_prone() -> Result<()> {
    let spawn_col = ChunkPos::new(0, 4, 0);
    let far_chunk = ChunkPos::new(20, 4, 0);
    let far_low = ChunkPos::new(20, 3, 0);
    let buried = Chunk::filled(BlockId(1));
    let spawn_safe = chunk_with(&[(0, 1, 0)]);
    let cases = [
        ("standing", 64.0, chunk_with(&[]), false, (false, false)),
        (
            "crouch",
            63.4,
            chunk_with(&[(0, 1, 0)]),
            true,
            (true, false),
        ),
        ("prone", 64.0, chunk_with(&[(0, 1, 0)]), true, (false, true)),
    ];
    for (idx, (label, y, upper, with_saved, (want_crouch, want_prone))) in
        cases.into_iter().enumerate()
    {
        let ticket = [60 + idx as u8; 32];
        let feet = [320.5, y, 0.5];
        let floor_y = if label == "crouch" { 14 } else { 15 };
        let disk = [
            (spawn_col, spawn_safe.clone()),
            (far_low, chunk_with(&[(0, floor_y, 0)])),
            (far_chunk, upper),
        ];
        let (mut st, _dir) = build_saved_state(
            regional_grants(ticket)?,
            [(ChunkPos::new(0, 0, 0), buried.clone())].into(),
            &disk,
        )?;
        st.ensure_player(PlayerId(1), &ticket, 0)?;
        let dim = st.route.cur_dim.as_str().to_owned();
        st.players.change_dimension(PlayerId(1), &dim, Some(feet));
        if with_saved {
            st.decks
                .saved_players
                .insert(PlayerId(1), saved_at(&dim, feet, None));
        }

        prepare_landing(&mut st, &ticket);
        assert!(st.grants.authorize(&ticket, far_chunk).is_some(), "{label}");
        assert!(st.grants.in_use(far_chunk), "{label}");
        assert!(!st.is_resident(spawn_col), "{label}");
        assert!(!st.is_resident(ChunkPos::new(0, 1, 0)), "{label}");
        assert!(!st.grants.in_use(spawn_col), "{label}");
        assert!(st.grants.authorize(&ticket, spawn_col).is_none(), "{label}");

        if with_saved {
            let joined = st.update_presence(&ticket, &DimScope::main(), PlayerMove::default())?;
            assert_eq!(joined.pose.feet, feet, "{label}");
            assert_eq!(
                (joined.pose.crouching, joined.pose.prone),
                (want_crouch, want_prone),
                "{label}"
            );
            assert!(st.grants.authorize(&ticket, far_chunk).is_some(), "{label}");
            assert!(!st.is_resident(spawn_col), "{label}");
        } else {
            assert_eq!(landing_feet(&st, &ticket)?, feet, "{label}");
        }
    }
    Ok(())
}

#[test]
fn low_remembered_without_valid_saved_presence_recovers_spawn_column() -> Result<()> {
    let spawn_col = ChunkPos::new(0, 4, 0);
    let far_chunk = ChunkPos::new(20, 4, 0);
    let far_low = ChunkPos::new(20, 3, 0);
    let feet = [320.5, 64.0, 0.5];
    let aboard = Aboard {
        space: 1,
        feet: [0.0; 3],
        yaw: 0.0,
        pitch: 0.0,
    };
    let cases = [
        ("missing", None, chunk_with(&[(0, 1, 0)])),
        (
            "wrong_dim",
            Some(saved_at("other", feet, None)),
            chunk_with(&[(0, 1, 0)]),
        ),
        (
            "aboard",
            Some(saved_at("main", feet, Some(aboard))),
            chunk_with(&[(0, 1, 0)]),
        ),
        (
            "buried",
            Some(saved_at("main", feet, None)),
            chunk_with(&[(0, 0, 0), (0, 1, 0)]),
        ),
    ];
    for (idx, (label, saved, upper)) in cases.into_iter().enumerate() {
        let ticket = [70 + idx as u8; 32];
        let buried = Chunk::filled(BlockId(1));
        let disk = [
            (ChunkPos::new(0, 1, 0), buried.clone()),
            (ChunkPos::new(0, 2, 0), buried.clone()),
            (ChunkPos::new(0, 3, 0), buried.clone()),
            (spawn_col, chunk_with(&[(0, 1, 0)])),
            (far_low, chunk_with(&[(0, 15, 0)])),
            (far_chunk, upper),
        ];
        let (mut st, _dir) = build_saved_state(
            regional_grants(ticket)?,
            [(ChunkPos::new(0, 0, 0), buried)].into(),
            &disk,
        )?;
        st.ensure_player(PlayerId(1), &ticket, 0)?;
        let dim = st.route.cur_dim.as_str().to_owned();
        st.players.change_dimension(PlayerId(1), &dim, Some(feet));
        if let Some(mut rec) = saved {
            if rec.dim == "main" {
                rec.dim = dim;
            }
            st.decks.saved_players.insert(PlayerId(1), rec);
        }

        prepare_landing(&mut st, &ticket);
        assert!(st.grants.authorize(&ticket, spawn_col).is_some(), "{label}");
        assert!(st.is_resident(spawn_col), "{label}");
        assert!(st.grants.authorize(&ticket, far_chunk).is_none(), "{label}");
    }
    Ok(())
}
