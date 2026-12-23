//! 远处的盘架、工艺卡位置和断面存读档后还在原处。

use mw_coord::from_i64;
use mw_vault::channels::LineKind;
use mw_vault::media::{Medium, Store};
use mw_vault_site::{Racks, Role, Site};
use mw_world::{BlockPos, Face, Registry};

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

#[test]
fn cut_faces_round_trip_far_from_the_origin() {
    let registry = Registry::new();
    let mut site = Site::new(&registry);
    let cable = Some(Role::Line(LineKind::Light, 0));
    for at in spots() {
        site.set_role(at, cable);
        site.set_role(at.offset([1, 0, 0]), cable);
        assert_eq!(site.toggle_cut(at, Face::PosX), Some(true), "{at:?}");
    }
    let bytes = site.save_cuts();
    let mut back = Site::new(&registry);
    back.load_cuts(&bytes).unwrap();
    assert_eq!(back.save_cuts(), bytes);
    for at in spots() {
        assert_ne!(back.cut_mask(at), 0, "{at:?}");
    }
}
