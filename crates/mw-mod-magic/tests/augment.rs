//! 改装舱站点测试：槽位、谐质扣减与半额返还、满槽拒绝、轮询补给与存档往返。

use mw_mod_magic::{AugmentPodView, AUGMENT_ESSENCES, AUGMENT_ESSENCE_CAP, AUGMENT_SLOTS};
use mw_runtime::sites::supply_link::Needs;
use mw_runtime::sites::Site;

fn fill_all(pod: &mut AugmentPodView, amount: u32) {
    for essence in AUGMENT_ESSENCES {
        pod.edit("fill", &[essence, &amount.to_string()]).unwrap();
    }
}

#[test]
fn installs_four_augments_fills_five_slots_and_refunds_half() {
    let mut pod = AugmentPodView::place(&[]).unwrap();
    fill_all(&mut pod, 50);

    pod.edit("install", &["load_ext"]).unwrap();
    pod.edit("install", &["night_vision"]).unwrap();
    pod.edit("install", &["high_jump"]).unwrap();
    pod.edit("install", &["heat_resist"]).unwrap();

    assert_eq!(pod.used_slots(), AUGMENT_SLOTS);
    assert_eq!(pod.free_slots(), 0);
    assert_eq!(pod.stock, [20, 30, 30, 40, 40]);

    let full_err = pod.edit("install", &["night_vision"]).unwrap_err();
    assert_eq!(full_err, "改装槽已满");

    assert_eq!(AugmentPodView::decode(&pod.encode()).unwrap(), pod);

    pod.edit("remove", &["load_ext"]).unwrap();
    assert_eq!(pod.used_slots(), 3);
    assert_eq!(pod.free_slots(), 2);
    assert_eq!(pod.stock, [35, 30, 30, 40, 45]);
    assert!(!pod.has_key("load_ext"));

    pod.edit("remove", &["night_vision"]).unwrap();
    assert_eq!(pod.used_slots(), 2);
    assert_eq!(pod.stock, [35, 30, 30, 45, 45]);
    assert_eq!(
        pod.edit("remove", &["night_vision"]).unwrap_err(),
        "未安装该改装项目"
    );
}

#[test]
fn rejects_insufficient_essence_and_duplicate_without_charging() {
    let mut pod = AugmentPodView::place(&[]).unwrap();
    pod.edit("fill", &["rigid", "30"]).unwrap();
    let err = pod.edit("install", &["load_ext"]).unwrap_err();
    assert_eq!(err, "铸不够");
    assert_eq!(pod.stock[0], 30);
    assert_eq!(pod.used_slots(), 0);

    pod.edit("fill", &["tough", "20"]).unwrap();
    pod.edit("install", &["night_vision"]).unwrap();
    assert_eq!(
        pod.edit("install", &["night_vision"]).unwrap_err(),
        "已安装该改装项目"
    );
    assert_eq!(pod.stock[3], 10);
}

#[test]
fn refund_above_auto_fill_cap_survives_save_and_load() {
    let mut pod = AugmentPodView::place(&[]).unwrap();
    pod.edit("fill", &["rigid", &AUGMENT_ESSENCE_CAP.to_string()])
        .unwrap();
    pod.edit("fill", &["cast", &AUGMENT_ESSENCE_CAP.to_string()])
        .unwrap();
    pod.edit("install", &["load_ext"]).unwrap();
    assert_eq!(pod.stock[0], AUGMENT_ESSENCE_CAP - 30);
    assert_eq!(pod.stock[4], AUGMENT_ESSENCE_CAP - 10);

    // 先补满，再卸下返还，确保返还部分不会被上限截断或存档拒绝。
    pod.edit("fill", &["rigid", "30"]).unwrap();
    pod.edit("fill", &["cast", "10"]).unwrap();
    pod.edit("remove", &["load_ext"]).unwrap();
    assert_eq!(pod.stock[0], AUGMENT_ESSENCE_CAP + 15);
    assert_eq!(pod.stock[4], AUGMENT_ESSENCE_CAP + 5);

    let got = pod.edit("fill", &["rigid", "10"]).unwrap();
    assert_eq!(got, 0u32.to_le_bytes());
    assert_eq!(AugmentPodView::decode(&pod.encode()).unwrap(), pod);
}

#[test]
fn needs_rotates_and_sleeps_when_all_buffers_full() {
    let mut pod = AugmentPodView::place(&[]).unwrap();
    assert_eq!(pod.need(), Some(("rigid".into(), AUGMENT_ESSENCE_CAP)));
    assert!(pod.delay_ms(0).is_some());

    let taken = pod.edit("fill", &["rigid", "120"]).unwrap();
    assert_eq!(taken, AUGMENT_ESSENCE_CAP.to_le_bytes());
    assert_eq!(pod.need(), Some(("flow".into(), AUGMENT_ESSENCE_CAP)));

    assert!(pod.advance(0, 1000, 0));
    assert_eq!(pod.need(), Some(("heat".into(), AUGMENT_ESSENCE_CAP)));

    fill_all(&mut pod, AUGMENT_ESSENCE_CAP);
    assert_eq!(pod.need(), None);
    assert_eq!(pod.delay_ms(1000), None);
    assert!(!pod.advance(1000, 2000, 0));
}

#[test]
fn decode_rejects_invalid_bytes() {
    assert!(AugmentPodView::decode(&[]).is_err());
    let mut bad = AugmentPodView::default().encode();
    bad[21] = 5;
    assert!(AugmentPodView::decode(&bad).is_err());

    let mut dup = AugmentPodView::default().encode();
    dup[22] = 2;
    dup.extend([0, 0]);
    assert!(AugmentPodView::decode(&dup).is_err());
}
