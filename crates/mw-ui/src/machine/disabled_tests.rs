//! 机器界面空槽右键切换禁用状态与禁用态绘制测试。

use crate::draw::{DrawList, IconKind};
use crate::input::{Button, UiEvent};
use crate::machine::{MachineModel, MachineScreen, MachineSpec, SlotRole, SlotSpec};
use crate::slots::Region;
use crate::ui_audio::UiSound;
use crate::Data;
use mw_items::{Inventory, ItemId, ItemRegistry, ItemStack, PlayerInv, RecipeRegistry};

struct ToggleBench {
    spec: MachineSpec,
    inv: Inventory,
    disabled: [bool; 2],
    toggles: Vec<usize>,
}

impl ToggleBench {
    fn new() -> Self {
        Self {
            spec: MachineSpec {
                title: "bench".to_owned(),
                height: 39.0,
                slots: vec![
                    SlotSpec {
                        x: 0.0,
                        y: 0.0,
                        role: SlotRole::Input,
                    },
                    SlotSpec {
                        x: 39.0,
                        y: 0.0,
                        role: SlotRole::Output,
                    },
                ],
                gauges: Vec::new(),
            },
            inv: Inventory::new(2),
            disabled: [false; 2],
            toggles: Vec::new(),
        }
    }
}

impl MachineModel for ToggleBench {
    fn spec(&self) -> &MachineSpec {
        &self.spec
    }

    fn inv(&self) -> &Inventory {
        &self.inv
    }

    fn inv_mut(&mut self) -> &mut Inventory {
        &mut self.inv
    }

    fn gauge(&self, _index: usize) -> (u64, u64) {
        (0, 1)
    }

    fn accepts(&self, slot: usize, _item: ItemId) -> bool {
        !self.slot_disabled(slot)
    }

    fn slot_disabled(&self, slot: usize) -> bool {
        self.disabled.get(slot).copied().unwrap_or(false)
    }

    fn toggle_slot_disabled(&mut self, slot: usize) -> bool {
        if slot >= 1 || self.inv.get(slot).is_some() {
            return false;
        }
        self.disabled[slot] = !self.disabled[slot];
        self.toggles.push(slot);
        true
    }
}

fn item_registry() -> ItemRegistry {
    ItemRegistry::from_json(r#"{"items":[{"key":"stone","name":"Stone","category":"material"}]}"#)
        .unwrap()
}

fn slot_center(screen: &MachineScreen, index: usize) -> (f32, f32) {
    let (rect, _) = screen
        .panel
        .slots
        .iter()
        .find(|&&(_, t)| t.region == Region::Machine && t.index == index)
        .unwrap();
    (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5)
}

#[test]
fn right_click_empty_machine_slot_toggles_disabled_without_recording_slot_op() {
    let reg = item_registry();
    let recipes = RecipeRegistry::from_json(&reg, r#"{"recipes":[]}"#).unwrap();
    let data = Data {
        items: &reg,
        recipes: &recipes,
    };
    let mut player = PlayerInv::new();
    let mut bench = ToggleBench::new();
    let mut screen = MachineScreen::new((800.0, 600.0), &bench, player.inv.len());

    let (x, y) = slot_center(&screen, 0);
    screen.event(&UiEvent::Move { x, y }, &data, &mut player, &mut bench);
    let actions = screen.event(
        &UiEvent::Press {
            button: Button::Right,
            shift: false,
        },
        &data,
        &mut player,
        &mut bench,
    );
    assert!(actions.is_empty());
    assert_eq!(bench.toggles, vec![0]);
    assert!(bench.slot_disabled(0));
    assert!(screen.panel.ops.is_empty(), "禁用切换不该记作普通槽位点击");
    assert_eq!(screen.take_sounds(), vec![UiSound::Toggle(true)]);

    // 绘制禁用斜叉与悬停提示。
    let mut list = DrawList::default();
    screen.draw(&data, &player, &bench, &mut list);
    assert!(list.cmds.iter().any(|c| matches!(
        c,
        crate::draw::DrawCmd::Icon {
            kind: IconKind::Close,
            ..
        }
    )));
    assert!(list
        .texts()
        .any(|t| t == crate::i18n::tr("ui.machine.slot_disabled")));

    // 再次空手右键重新启用。
    screen.event(
        &UiEvent::Press {
            button: Button::Right,
            shift: false,
        },
        &data,
        &mut player,
        &mut bench,
    );
    assert!(!bench.slot_disabled(0));
    assert_eq!(screen.take_sounds(), vec![UiSound::Toggle(false)]);

    // 成品格不触发禁用切换。
    let (ox, oy) = slot_center(&screen, 1);
    screen.event(
        &UiEvent::Move { x: ox, y: oy },
        &data,
        &mut player,
        &mut bench,
    );
    screen.event(
        &UiEvent::Press {
            button: Button::Right,
            shift: false,
        },
        &data,
        &mut player,
        &mut bench,
    );
    assert_eq!(bench.toggles, vec![0, 0]);

    // 光标持物时右键不触发禁用切换。
    player.cursor.0 = Some(ItemStack::new(reg.id("stone").unwrap(), 1));
    screen.event(&UiEvent::Move { x, y }, &data, &mut player, &mut bench);
    screen.event(
        &UiEvent::Press {
            button: Button::Right,
            shift: false,
        },
        &data,
        &mut player,
        &mut bench,
    );
    assert_eq!(bench.toggles, vec![0, 0]);

    // 槽位非空时不触发禁用切换。
    player.cursor.0 = None;
    bench
        .inv
        .set(0, Some(ItemStack::new(reg.id("stone").unwrap(), 1)));
    screen.event(
        &UiEvent::Press {
            button: Button::Right,
            shift: false,
        },
        &data,
        &mut player,
        &mut bench,
    );
    assert_eq!(bench.toggles, vec![0, 0]);
}
