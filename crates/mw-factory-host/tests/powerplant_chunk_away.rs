//! 设备跨区块、其中一块流出时，设备状态不能丢。
mod incinerator_kit;

use incinerator_kit::*;
use mw_world::{Chunk, ChunkPos, WorldEvent, AIR};

/// 烟囱所在区块流出、远处又来了区块时，炉子还在原地：存着的能量不能因此清零。
/// 单机入口把纯地形区块从设备事件里滤掉，服务端入口给完整事件，两条路都要守住。
#[test]
fn the_plant_keeps_its_energy_while_the_chunk_over_it_is_away() {
    for single_player in [true, false] {
        let mut s = Site::open(None);
        s.build();
        s.insert(ITEM_IN, "plastic_scrap", 7);
        s.run(50, 2_000);
        let before = s.buffered();
        assert!(before > 0);
        let feed = |s: &mut Site, device_events: &[WorldEvent]| {
            let events = s.world.drain_events();
            if single_player {
                s.state
                    .on_events_with_chests(&s.world, device_events, &events, &mut s.chests);
            } else {
                s.state.on_events(&s.world, &events, &mut s.chests);
            }
        };
        let chunk = s.world.remove_chunk(ABOVE).unwrap();
        feed(&mut s, &[WorldEvent::ChunkUnloaded(ABOVE)]);
        s.world
            .insert_chunk(ChunkPos::new(5, 0, 0), Chunk::filled(AIR));
        feed(&mut s, &[]);
        assert_eq!(s.buffered(), before, "单机入口：{single_player}");
        s.world.insert_chunk(ABOVE, chunk);
        feed(&mut s, &[WorldEvent::ChunkLoaded(ABOVE)]);
        assert_eq!(s.buffered(), before, "单机入口：{single_player}");
    }
}
