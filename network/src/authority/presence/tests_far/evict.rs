//! 驻留的区块分在世界两头时，仍能比出谁更远并淘汰它。
use super::places;
use super::rig::site;
use anyhow::Result;
use mw_world::{coord, Chunk, ChunkPos};

/// 出生点的区块还驻留着，人在远处。驻留满了，让出来的是出生点那块。
#[test]
fn a_chunk_at_the_other_end_of_the_world_makes_room() -> Result<()> {
    for at in [places()[1], places()[2]] {
        let mut site = site(at, &[])?;
        let here = site.home;
        let centers = [here];
        let spawn = ChunkPos::new(coord(0), coord(0), coord(0));
        let [near, next] = [2, 3].map(|n| ChunkPos::new(here.x + coord(n), here.y, here.z));
        let mut put = |pos, limit| {
            site.st
                .install_with_limit(pos, Chunk::default(), limit, &centers)
        };
        put(spawn, 64)?;
        put(near, 64)?;
        put(next, 2)?;
        let kept = |pos| site.st.is_resident(pos);
        assert!(!kept(spawn) && kept(near) && kept(next), "{at}");
    }
    Ok(())
}
