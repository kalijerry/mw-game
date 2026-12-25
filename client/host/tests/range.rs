//! 开放范围跟着设置走：打开时按要的来，玩到一半放大、调小都立刻生效。
use mw_local_host::{HostConfig, Range};
use mw_net::SessionEvent;
use mw_world::{ChunkPos, ChunkSource};
use std::time::{Duration, Instant};

#[allow(dead_code)] // 台架里挖放那些这里用不到。
mod yard;
use yard::{new_world, Yard};

/// 要一块，等到了或等满 `wait`。
fn arrives(yard: &mut Yard, at: ChunkPos, wait: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < wait {
        yard.session.chunk_source().try_generate(at);
        for event in yard.pump() {
            if matches!(event, SessionEvent::ChunkUpdated { pos, .. } if pos == at) {
                return true;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

#[test]
fn the_open_range_follows_the_settings_while_playing() {
    let tmp = tempfile::tempdir().unwrap();
    let mut cfg = HostConfig::new(new_world(tmp.path(), "a", 5));
    cfg.range = Range {
        view: [3, 2],
        sim: 2,
    };
    let mut yard = Yard::open(cfg);
    assert_eq!(yard.session.open_radius(), Some(3));
    assert_eq!(yard.session.server_sim_distance(), Some(2));
    let here = yard.at.chunk();
    let east = |n| ChunkPos::new(here.x + n, here.y, here.z);
    let (soon, long) = (Duration::from_secs(1), Duration::from_secs(20));
    assert!(arrives(&mut yard, east(2), long));
    assert!(!arrives(&mut yard, east(14), soon));

    // 比独立服务端的默认范围还大也行，人不用动。
    let wide = Range {
        view: [16, 6],
        sim: 10,
    };
    assert_eq!(yard.host.set_range(&yard.session, wide), Some([16, 6]));
    assert_eq!(yard.host.set_range(&yard.session, wide), None);
    assert_eq!(yard.session.server_sim_distance(), Some(10));
    assert!(arrives(&mut yard, east(14), long));

    let small = Range {
        view: [4, 2],
        sim: 2,
    };
    assert_eq!(yard.host.set_range(&yard.session, small), Some([4, 2]));
    assert!(!arrives(&mut yard, east(12), soon));
    assert!(arrives(&mut yard, east(4), long));

    // 超过上限（MAX_OWNER_VIEW = [64, 8]）的收到上限，模拟距离不超过 24。
    let huge = Range {
        view: [80, 12],
        sim: 64,
    };
    assert_eq!(yard.host.set_range(&yard.session, huge), Some([64, 8]));
    assert_eq!(yard.session.server_sim_distance(), Some(24));
    assert!(yard.upsets.is_empty(), "{:?}", yard.upsets);
    assert_eq!(yard.close(), []);
}
