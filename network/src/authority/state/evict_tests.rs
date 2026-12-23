//! 走远之后边收边丢：不能每收一块就把驻留表查一遍，选好的一批也不能过期。

use super::residency_tests::{build_state, move_to};
use super::*;
use mw_world::{Chunk, ChunkPos};

const LIMIT: usize = 1500;

/// 驻留满 [`LIMIT`] 块、玩家已经走到别处的状态。
fn full_and_away() -> Result<AuthorityState> {
    let mut st = build_state([1, 1])?;
    for i in 0..LIMIT as i64 {
        let p = ChunkPos::new(i % 50, 0, i / 50);
        st.install_with_limit(p, Chunk::default(), LIMIT, &[])?;
    }
    move_to(&mut st, ChunkPos::new(200, 0, 0));
    Ok(st)
}

#[test]
fn a_full_server_does_not_search_everything_for_each_new_chunk() -> Result<()> {
    let mut st = full_and_away()?;
    for x in 0..1000_i64 {
        let centers = st.active_centers();
        let p = ChunkPos::new(200 + x, 5, 0);
        st.install_with_limit(p, Chunk::default(), LIMIT, &centers)?;
        assert_eq!(st.resident.len(), LIMIT);
    }
    // 每批 1500 / 32 = 46 块，1000 块要查 22 遍。
    assert!(st.evictable.scans <= 22, "查了 {} 遍", st.evictable.scans);
    Ok(())
}

#[test]
fn a_picked_chunk_the_player_went_back_to_is_kept() -> Result<()> {
    let mut st = full_and_away()?;
    let centers = st.active_centers();
    let fill = |st: &mut AuthorityState, x: i64| {
        st.install_with_limit(
            ChunkPos::new(300 + x, 5, 0),
            Chunk::default(),
            LIMIT,
            &centers,
        )
    };
    fill(&mut st, 0)?;
    let next = |st: &mut AuthorityState| st.evict_candidate(&centers, ChunkPos::new(0, 9, 0));
    let visited = next(&mut st).unwrap();
    // 回去看过又离开：它成了最近用过的。
    st.world.step().unwrap();
    move_to(&mut st, visited);
    st.world.step().unwrap();
    move_to(&mut st, ChunkPos::new(200, 0, 0));
    let edited = next(&mut st).unwrap();
    assert_ne!(edited, visited);
    st.dirty_chunks.insert(edited);
    let forced = next(&mut st).unwrap();
    st.set_force_loaded(forced, true);
    // 选好的一批共 46 块，用不完它就不会再查。
    for x in 1..25 {
        fill(&mut st, x)?;
    }
    for p in [visited, edited, forced] {
        assert!(st.is_resident(p), "{p:?} 不该丢");
    }
    assert_eq!(st.evictable.scans, 1);
    Ok(())
}
