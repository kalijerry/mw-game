//! 指着格子按键：记下的必须是服务端认得的点选和丢出。

use super::*;
use crate::slot_ops::{KIND_CLICK, KIND_THROW};
use mw_items::{ItemRegistry, ItemStack, PlayerInv};

struct Bag<'a>(&'a mut PlayerInv);

impl Containers for Bag<'_> {
    fn parts(&mut self, region: Region) -> Option<(&mut Inventory, &mut Cursor)> {
        match region {
            Region::Player => Some((&mut self.0.inv, &mut self.0.cursor)),
            Region::Off => Some((&mut self.0.off, &mut self.0.cursor)),
            _ => None,
        }
    }
    fn cursor(&mut self) -> &mut Cursor {
        &mut self.0.cursor
    }
    fn quick_move(&mut self, _reg: &ItemRegistry, _t: Target) {}
    fn take_result(&mut self, _reg: &ItemRegistry, _all: bool) {}
}

fn over(index: usize) -> SlotPanel {
    let t = Target {
        region: Region::Player,
        index,
    };
    let mut panel = SlotPanel::new(vec![(Rect::new(0.0, 0.0, 10.0, 10.0), t)]);
    panel.pointer = (1.0, 1.0);
    panel
}

fn clicks(panel: &SlotPanel) -> Vec<(u8, u16, u32)> {
    panel
        .ops
        .iter()
        .map(|o| (o.kind, o.slot, o.count))
        .collect()
}

#[test]
fn number_offhand_and_drop_keys_become_clicks_and_throws() {
    let reg = ItemRegistry::from_json(
        r#"{"items":[{"key":"stone","name":"石头","category":"material"},{"key":"dirt","name":"泥土","category":"material"}]}"#,
    )
    .expect("物品表");
    let stone = reg.id("stone").expect("石头");
    let dirt = reg.id("dirt").expect("泥土");
    let mut player = PlayerInv::new();
    player.inv.set(9, Some(ItemStack::new(stone, 5)));
    player.inv.set(2, Some(ItemStack::new(dirt, 3)));
    let mut panel = over(9);

    panel.event(&UiEvent::Key(Key::Number(3)), &reg, &mut Bag(&mut player));
    assert_eq!(player.inv.get(2), Some(ItemStack::new(stone, 5)));
    assert_eq!(player.inv.get(9), Some(ItemStack::new(dirt, 3)));
    assert_eq!(
        clicks(&panel),
        [(KIND_CLICK, 9, 0), (KIND_CLICK, 2, 0), (KIND_CLICK, 9, 0)]
    );

    panel.ops.clear();
    panel.event(&UiEvent::Key(Key::SwapHands), &reg, &mut Bag(&mut player));
    assert_eq!(player.off.get(0), Some(ItemStack::new(dirt, 3)));
    assert_eq!(player.inv.get(9), None);

    player.inv.set(9, Some(ItemStack::new(stone, 4)));
    panel.ops.clear();
    let out = panel.event(&UiEvent::Key(Key::Drop), &reg, &mut Bag(&mut player));
    assert_eq!(out, [SlotEvent::Dropped(ItemStack::new(stone, 1))]);
    assert_eq!(player.inv.get(9), Some(ItemStack::new(stone, 3)));
    assert_eq!(player.cursor.0, None);
    assert_eq!(
        clicks(&panel),
        [(KIND_CLICK, 9, 0), (KIND_THROW, 0, 1), (KIND_CLICK, 9, 0)]
    );

    panel.event(&UiEvent::Key(Key::DropStack), &reg, &mut Bag(&mut player));
    assert_eq!(player.inv.get(9), None);
}

struct Machine<'a>(&'a mut PlayerInv, &'a mut Inventory);

impl Containers for Machine<'_> {
    fn parts(&mut self, region: Region) -> Option<(&mut Inventory, &mut Cursor)> {
        match region {
            Region::Player => Some((&mut self.0.inv, &mut self.0.cursor)),
            Region::Machine => Some((self.1, &mut self.0.cursor)),
            _ => None,
        }
    }
    fn cursor(&mut self) -> &mut Cursor {
        &mut self.0.cursor
    }
    fn hand_keys(&self, region: Region) -> KeyMode {
        match region {
            Region::Machine => KeyMode::Paced,
            _ => KeyMode::Now,
        }
    }
    fn quick_move(&mut self, _reg: &ItemRegistry, _t: Target) {}
    fn take_result(&mut self, _reg: &ItemRegistry, _all: bool) {}
}

#[test]
fn a_paced_machine_slot_moves_one_step_per_tick() {
    let reg = ItemRegistry::from_json(
        r#"{"items":[{"key":"stone","name":"石头","category":"material"}]}"#,
    )
    .expect("物品表");
    let stone = reg.id("stone").expect("石头");
    let mut player = PlayerInv::new();
    let mut machine = Inventory::new(1);
    machine.set(0, Some(ItemStack::new(stone, 5)));
    let t = Target {
        region: Region::Machine,
        index: 0,
    };
    let mut panel = SlotPanel::new(vec![(Rect::new(0.0, 0.0, 10.0, 10.0), t)]);
    panel.pointer = (1.0, 1.0);

    panel.event(
        &UiEvent::Key(Key::Number(1)),
        &reg,
        &mut Machine(&mut player, &mut machine),
    );
    assert_eq!(player.cursor.0, Some(ItemStack::new(stone, 5)));
    assert_eq!(player.inv.get(0), None);
    // 按键那一帧的节拍不走步。
    assert_eq!(
        panel.step(&reg, &mut Machine(&mut player, &mut machine)),
        None
    );
    assert_eq!(player.inv.get(0), None);
    panel.step(&reg, &mut Machine(&mut player, &mut machine));
    assert_eq!(player.inv.get(0), Some(ItemStack::new(stone, 5)));

    machine.set(0, Some(ItemStack::new(stone, 3)));
    panel.event(
        &UiEvent::Key(Key::Drop),
        &reg,
        &mut Machine(&mut player, &mut machine),
    );
    assert_eq!(machine.get(0), Some(ItemStack::new(stone, 2)));
    assert_eq!(player.cursor.0, Some(ItemStack::new(stone, 1)));
    panel.step(&reg, &mut Machine(&mut player, &mut machine));
    let thrown = panel.step(&reg, &mut Machine(&mut player, &mut machine));
    assert_eq!(thrown, Some(ItemStack::new(stone, 1)));
    assert_eq!(player.cursor.0, None);
}

#[test]
fn middle_click_copies_a_stack_in_creative_and_locks_otherwise() {
    let reg = ItemRegistry::from_json(
        r#"{"items":[{"key":"stone","name":"石头","category":"material"}]}"#,
    )
    .expect("物品表");
    let stone = reg.id("stone").expect("石头");
    let mut player = PlayerInv::new();
    player.inv.set(9, Some(ItemStack::new(stone, 5)));
    let press = UiEvent::Press {
        button: Button::Middle,
        shift: false,
    };
    let mut panel = over(9);
    let out = panel.event(&press, &reg, &mut Bag(&mut player));
    assert_eq!(out, [SlotEvent::ToggleLock(9)]);
    assert_eq!(player.cursor.0, None);

    panel.clone_on_middle = true;
    panel.ops.clear();
    panel.event(&press, &reg, &mut Bag(&mut player));
    assert_eq!(player.inv.get(9), Some(ItemStack::new(stone, 5)));
    let full = reg.max_stack(stone);
    assert_eq!(player.cursor.0, Some(ItemStack::new(stone, full)));
    assert_eq!(panel.ops.len(), 1);
    assert_eq!(panel.ops[0].kind, crate::slot_ops::KIND_PALETTE);
}
