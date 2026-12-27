//! 用自带包检查手持物、基础款、单部位覆盖和同一件物品下的换装。
use super::{assets::Assets, sleeves::Sleeves};
use mw_scene::voxel::{figure::Style, held::ARM_IMAGES};

#[test]
fn every_block_of_the_pack_can_be_held() {
    let assets = Assets::load().unwrap();
    let names: Vec<String> = assets.block_names();
    let missing: Vec<&String> = names.iter().filter(|n| assets.block(n).is_none()).collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn the_arm_has_one_image_per_part() {
    let assets = Assets::load().unwrap();
    for style in Style::ALL {
        assert_eq!(assets.arm(("", style)).len(), ARM_IMAGES.len());
    }
}

#[test]
fn changing_outfit_keeps_the_held_image_and_refreshes_the_arm_once() {
    let assets = Assets::load().unwrap();
    let smith = ("", Style::Smith);
    let suit = ("", Style::Suit);
    let item = assets.arm(smith)[0].clone();
    let mut images = vec![item.clone()];
    let mut sleeves = Sleeves::default();
    sleeves.sync(&assets, &mut images, smith);
    let old = sleeves.image_key();
    sleeves.sync(&assets, &mut images, suit);
    let changed = sleeves.image_key();
    assert_ne!(old, changed);
    assert_ne!(assets.arm(smith), assets.arm(suit));
    assert_eq!(images[0], item);
    assert_eq!(&images[1..], assets.arm(suit));
    sleeves.sync(&assets, &mut images, suit);
    assert_eq!(changed, sleeves.image_key());
    sleeves.sync(&assets, &mut images, ("missing", Style::Ranger));
    assert_eq!(&images[1..], assets.arm(("", Style::Ranger)));
    sleeves.sync(&assets, &mut images, smith);
    assert_eq!(&images[1..], assets.arm(smith));
}
