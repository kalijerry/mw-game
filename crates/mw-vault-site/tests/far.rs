//! 远处的盘架、工艺卡位置和断面存读档后还在原处。

use mw_coord::from_i64;
use mw_vault::media::{Medium, Store};
use mw_vault_site::Racks;
use mw_world::BlockPos;

fn spots() -> Vec<BlockPos> {
    let far: [i64; 3] = [0, (1 << 31) + 4096, -99_900_000_000];
    far.into_iter()
        .filter_map(from_i64)
        .map(|x| BlockPos::new(x, 64, x))
        .collect()
}

#[test]
fn racks_round_trip_far_from_the_origin() {
    let mut racks = Racks::new();
    for at in spots() {
        let mut disk = Store::disk(Medium::Item, 1).unwrap();
        disk.insert(1, 5);
        racks.insert(at, 0, disk).unwrap();
    }
    let name = |_| Some("item".to_string());
    let bytes = racks.save(&name);
    let mut back = Racks::new();
    assert_eq!(back.load(&bytes, &|_| Some(1)), Ok(0));
    for at in spots() {
        assert!(back.disk(at, 0).is_some(), "{at:?}");
    }
    assert_eq!(back.save(&name), bytes);
}
