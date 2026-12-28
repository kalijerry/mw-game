//! 供电条有自己的位置，哪种格数和液槽的摆法都不压住它。

use mw_machine_ui::{sized_layout, TankCell};
use mw_ui::draw::Color;
use mw_ui::machine::GaugeKind;
use mw_ui::Rect;

fn tank(output: bool) -> TankCell {
    TankCell {
        output,
        color: Color(0, 0, 0, 255),
        name: "液".into(),
    }
}

#[test]
fn nothing_covers_the_power_bar() {
    for inputs in 0..=9 {
        for tanks in 0..=4 {
            let tanks: Vec<_> = (0..tanks).map(|_| tank(false)).collect();
            let spec = sized_layout("机器", inputs, 2, &tanks);
            let mut bars = spec.gauges.iter();
            let Some(power) = bars.find(|g| g.kind == GaugeKind::Energy) else {
                panic!("没有供电条");
            };
            let right = power.rect.x + power.rect.w;
            let cells = spec.slots.iter().map(|s| Rect::new(s.x, s.y, 36.0, 36.0));
            let others = spec.gauges.iter().filter(|g| g.kind != GaugeKind::Energy);
            for r in cells.chain(others.map(|g| g.rect)) {
                assert!(
                    r.w == 0.0 || power.rect.w == 0.0 || r.x >= right,
                    "{inputs} 格 {} 罐",
                    tanks.len()
                );
            }
        }
    }
}
