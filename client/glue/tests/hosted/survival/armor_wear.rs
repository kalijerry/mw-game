//! 手持护甲右键穿上：真客户端的右键分发接进程内服务端。
use crate::{world, World};
use mw_items::ItemStack;
use mw_net_glue::Stepper;
use mw_player::FrameInput;

/// 右键一下，交回这一下有没有点开窗口。
fn click(b: &mut Stepper) -> bool {
    let out = b.frame_out(FrameInput {
        use_pressed: true,
        use_held: true,
        ..Default::default()
    });
    b.beats(5).unwrap();
    out.opened.is_some() || out.chest.is_some()
}

fn worn(b: &Stepper, slot: usize) -> Option<ItemStack> {
    b.inv.armor.get(slot)
}

fn one(b: &Stepper, key: &str) -> Option<ItemStack> {
    Some(ItemStack::new(b.items.id(key).expect(key), 1))
}

#[test]
fn right_click_wears_each_part_and_swaps_the_old_one_into_the_hand() {
    let World { bench: mut b, .. } = world(2026);
    // 对着天空点，不指着任何方块。
    b.aim([0.5, 4.0, -0.5]);
    let parts = ["helmet", "chestplate", "leggings", "boots"];
    for (slot, part) in parts.into_iter().enumerate() {
        let key = format!("iron_{part}");
        b.hold(&key, 1).unwrap();
        let want = one(&b, &key);
        assert!(!click(&mut b));
        b.until("穿上了", |b| worn(b, slot) == want).unwrap();
        assert_eq!(b.inv.held(), None, "{key} 离开了手里");
    }
    // 换头盔：原来那顶回到手里。
    b.hold("copper_helmet", 1).unwrap();
    let (old, new) = (one(&b, "iron_helmet"), one(&b, "copper_helmet"));
    click(&mut b);
    b.until("换上铜盔", |b| worn(b, 0) == new).unwrap();
    assert_eq!(b.inv.held(), old);
    // 服务端下发一份新背包，结果仍在。
    b.command("/give stick 1".into(), |b| b.count("stick") >= 1)
        .unwrap();
    b.beats(5).unwrap();
    assert_eq!((worn(&b, 0), b.inv.held()), (new, old));
}

#[test]
fn right_click_on_a_chest_opens_it_and_wears_nothing() {
    let World { bench: mut b, .. } = world(2026);
    b.set([0, 0, -1], "base:chest").unwrap();
    b.hold("iron_helmet", 1).unwrap();
    b.aim([0.5, 0.5, -0.5]);
    let held = one(&b, "iron_helmet");
    assert!(click(&mut b), "开了窗");
    assert_eq!((worn(&b, 0), b.inv.held()), (None, held));
}
