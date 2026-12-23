//! 机器流体槽到 `GaugeKind::Fluid` 竖直流体液柱槽的只读投影。

use mw_machine::Machine;
use mw_ui::draw::Color;
use mw_ui::i18n::tr_args;
use mw_ui::machine::{GaugeKind, GaugeSpec};
use mw_ui::Rect;

/// 机器单个流体槽快照（当前量与容量，单位 mL）。
pub(crate) struct FluidTankSnap {
    pub(crate) amount: u64,
    pub(crate) capacity: u64,
}

fn fluid_palette(id: u32) -> Color {
    const PALETTE: [u32; 8] = [
        0x3a82c4, 0xd96b27, 0x66b8d9, 0x52a868, 0x8b6fd6, 0xc4a03a, 0xd1587a, 0x4aa3e8,
    ];
    Color::rgb(PALETTE[(id as usize) % PALETTE.len()])
}

/// 采集机器所有输入/输出流体槽并追加 `GaugeKind::Fluid` 竖直流体液柱槽。
pub(crate) fn collect_fluid_gauges(
    machine: &Machine,
    gauges: &mut Vec<GaugeSpec>,
) -> Vec<FluidTankSnap> {
    let mut snaps = Vec::new();
    let in_count = machine.tanks_in.len().min(2);
    for (idx, tank) in machine.tanks_in.iter().take(in_count).enumerate() {
        let guard = tank.read().unwrap_or_else(|e| e.into_inner());
        let cap = u64::from(guard.capacity());
        let (amt, col) = guard
            .contents()
            .map_or((0, Color(0, 0, 0, 255)), |(fid, a)| {
                (u64::from(a), fluid_palette(fid))
            });
        let h = if in_count == 1 { 78.0 } else { 37.0 };
        let y = 6.0 + idx as f32 * 41.0;
        let n = (idx + 1).to_string();
        gauges.push(GaugeSpec {
            rect: Rect::new(25.0, y, 12.0, h),
            kind: GaugeKind::Fluid(col),
            label: tr_args("ui.machine.fluid_in", &[("n", &n)]),
        });
        snaps.push(FluidTankSnap {
            amount: amt,
            capacity: cap.max(1),
        });
    }

    let out_count = machine.tanks_out.len().min(2);
    for (idx, tank) in machine.tanks_out.iter().take(out_count).enumerate() {
        let guard = tank.read().unwrap_or_else(|e| e.into_inner());
        let cap = u64::from(guard.capacity());
        let (amt, col) = guard
            .contents()
            .map_or((0, Color(0, 0, 0, 255)), |(fid, a)| {
                (u64::from(a), fluid_palette(fid))
            });
        let x = 314.0 + idx as f32 * 16.0;
        let n = (idx + 1).to_string();
        gauges.push(GaugeSpec {
            rect: Rect::new(x, 6.0, 14.0, 78.0),
            kind: GaugeKind::Fluid(col),
            label: tr_args("ui.machine.fluid_out", &[("n", &n)]),
        });
        snaps.push(FluidTankSnap {
            amount: amt,
            capacity: cap.max(1),
        });
    }
    snaps
}
