//! 后期守卫塔（`rig`）与捕兽夹（`snare`/`rearm`）的宿主接口，复用 `mw_mod_combat` 命令规则。

use super::driver::CombatHost;
use super::sites::SiteKind;
use mw_combat::tools_base_turrets_later::{Kind as CreatureKind, Tower, Upgrade};
use mw_runtime::{Coord, System};

/// 通过方块同步登记的守卫塔默认储能容量倍数（可容纳的满耗射击次数）。
pub const RIG_CAP_SHOTS: u32 = 20;

impl CombatHost {
    /// 只读查询某格方块处的守卫塔。
    pub fn rig_at(&self, block_pos: [Coord; 3]) -> Option<&Tower> {
        self.view().later.rigs.get(&block_pos)
    }

    /// 给守卫塔充入能量，返回实际充入量；没有守卫塔返回 0。
    pub fn rig_charge(&mut self, now_ms: u64, block_pos: [Coord; 3], units: u32) -> u32 {
        let [x, y, z] = block_pos;
        self.send_n(now_ms, &format!("rig_charge {x} {y} {z} {units}"))
            .unwrap_or(0)
    }

    /// 设置守卫塔目标类别开关；玩家与中立始终返回 `false`。
    pub fn rig_set_target(
        &mut self,
        now_ms: u64,
        block_pos: [Coord; 3],
        kind: CreatureKind,
        on: bool,
    ) -> bool {
        let key = match kind {
            CreatureKind::Surface => "surface",
            CreatureKind::Cave => "cave",
            CreatureKind::Elite => "elite",
            CreatureKind::Player | CreatureKind::Neutral => return false,
        };
        let [x, y, z] = block_pos;
        let cmd = format!("rig_target {x} {y} {z} {key} {}", u8::from(on));
        self.send_n(now_ms, &cmd) == Some(1)
    }

    /// 为守卫塔装入改装件；失败返回原因。
    pub fn rig_add_upgrade(
        &mut self,
        now_ms: u64,
        block_pos: [Coord; 3],
        upgrade: Upgrade,
    ) -> Result<(), String> {
        let key = match upgrade {
            Upgrade::Rate => "rate",
            Upgrade::Range => "range",
            Upgrade::Efficiency => "efficiency",
        };
        let [x, y, z] = block_pos;
        let cmd = format!("rig_up {x} {y} {z} {key}");
        self.sys.command(now_ms, cmd.as_bytes()).map(|_| ())
    }

    /// 给守卫塔装上供电扩展；失败返回原因。
    pub fn rig_attach_expander(
        &mut self,
        now_ms: u64,
        block_pos: [Coord; 3],
    ) -> Result<(), String> {
        let [x, y, z] = block_pos;
        let cmd = format!("rig_expander {x} {y} {z}");
        self.sys.command(now_ms, cmd.as_bytes()).map(|_| ())
    }

    /// 查询某格捕兽夹方块当前是否处于张开状态；没有捕兽夹返回 `None`。
    pub fn snare_armed(&self, block_pos: [Coord; 3]) -> Option<bool> {
        let cell = SiteKind::Snare.cell(block_pos);
        self.view().later.snares.get(&cell).map(|s| s.armed())
    }

    /// 重新张开指定方块位置处的捕兽夹；位置没有捕兽夹返回 `false`。
    pub fn rearm_snare(&mut self, now_ms: u64, block_pos: [Coord; 3]) -> bool {
        let [x, y, z] = SiteKind::Snare.cell(block_pos);
        let cmd = format!("rearm {x} {y} {z}");
        self.sys.command(now_ms, cmd.as_bytes()).is_ok()
    }
}
