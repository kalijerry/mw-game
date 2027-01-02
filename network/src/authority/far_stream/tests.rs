//! 错误载荷不会污染上一次的瓦片，两个传输不能绕过同一玩家的窗口。
use super::*;
use mw_session::PlayerId;

#[test]
fn malformed_tile_and_invalid_delta_never_modify_the_baseline() {
    let key = Key {
        at: [-1, 2],
        step: 8,
    };
    let mut tile = Tile {
        key,
        index: EditIndex {
            version: 1,
            digest: 0,
        },
        palette: vec!["base:grass".into()],
        columns: vec![Column { y: 18, paint: 0 }; COUNT],
    };
    tile.index.digest = wire::digest(&tile);
    assert_eq!(Tile::decode(key, &tile.encode()).unwrap(), tile);
    let mut bad = tile.clone();
    bad.columns[37].paint = 1;
    bad.index.digest = wire::digest(&bad);
    assert!(Tile::decode(key, &bad.encode()).is_err());
    bad.index.version = 2;
    bad.index.digest = wire::digest(&bad);
    assert!(wire::read(key, &wire::delta(&bad, &tile), Some(&tile)).is_err());
    bad.palette.push("base:stone".into());
    bad.index.digest = wire::digest(&bad);
    let delta = wire::delta(&bad, &tile);
    assert!(wire::read(key, &delta, None).is_err());
    assert!(wire::read(key, &delta, Some(&bad)).is_err());
    let Reply::Edit(changed) = wire::read(key, &delta, Some(&tile)).unwrap() else {
        panic!()
    };
    assert_eq!(changed, bad);
    assert_eq!(tile.columns[37].paint, 0);
    assert!(wire::parse(&wire::request(Key { step: 3, ..key }, EditIndex::default())).is_err());
    assert!(Key {
        at: [Coord::MAX, Coord::MIN],
        step: 128
    }
    .origin()
    .is_err());
}

#[test]
fn overlapping_requests_and_exact_bytes_share_one_player_quota() {
    let b = budget::Budget::new(StreamLimits {
        bytes_per_second: 1024,
        in_flight: 1,
        ..Default::default()
    });
    let one = PlayerId(9);
    let first = b.enter(one).unwrap();
    assert!(b.enter(one).is_err());
    assert!(b.enter(PlayerId(8)).is_ok());
    assert!(first.charge(512));
    assert!(!first.charge(513));
    drop(first);
    let second = b.enter(one).unwrap();
    assert!(second.charge(512));
    drop(second);
    assert!(b.enter(one).is_err());
    assert!(b.enter(PlayerId(8)).is_ok());
}
