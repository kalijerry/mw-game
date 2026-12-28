//! 大容器在最小窗口里：背包挪到右侧，所有格子都在屏幕内且互不重叠。

use mw_items::Inventory;
use mw_ui::machine::{MachineModel, MachineScreen, MachineSpec, SlotRole, SlotSpec};

struct Big(MachineSpec, Inventory);

impl MachineModel for Big {
    fn spec(&self) -> &MachineSpec {
        &self.0
    }
    fn inv(&self) -> &Inventory {
        &self.1
    }
    fn inv_mut(&mut self) -> &mut Inventory {
        &mut self.1
    }
    fn gauge(&self, _index: usize) -> (u64, u64) {
        (0, 1)
    }
}

fn big(slots: usize) -> Big {
    let spec = MachineSpec {
        title: "big".into(),
        height: slots.div_ceil(9) as f32 * 39.0,
        slots: (0..slots)
            .map(|i| SlotSpec {
                x: (i % 9) as f32 * 39.0,
                y: (i / 9) as f32 * 39.0,
                role: SlotRole::Input,
            })
            .collect(),
        gauges: Vec::new(),
    };
    Big(spec, Inventory::new(slots))
}

#[test]
fn every_slot_of_a_large_chest_stays_on_the_minimum_screen() {
    let (w, h) = (750.0, 474.0);
    // 63 格背包是装满背带的上限。
    for capacity in [36, 63] {
        let screen = MachineScreen::new((w, h), &big(72), capacity);
        let slots = &screen.panel.slots;
        assert_eq!(slots.len(), 72 + capacity);
        for (i, (a, _)) in slots.iter().enumerate() {
            assert!(a.x >= 0.0 && a.y >= 0.0 && a.right() <= w && a.bottom() <= h);
            for (b, _) in &slots[i + 1..] {
                let apart = a.right() <= b.x || b.right() <= a.x;
                assert!(apart || a.bottom() <= b.y || b.bottom() <= a.y);
            }
        }
    }
}
