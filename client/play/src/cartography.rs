//! 制图台方块尾部装配、望远镜平滑变焦与玩家最近死亡坐标（纯底座，零额外依赖）。

pub use mw_sandbox::cartography::{
    ITEM_CLOCK, ITEM_COMPASS, ITEM_FILLED_MAP, ITEM_RECOVERY_COMPASS, ITEM_SPYGLASS,
};
use mw_world::Coord;

/// 望远镜完全拉近时的视野缩放系数（与 `mw_map::SPYGLASS_FOV_SCALE` 一致）。
pub const SPYGLASS_FOV_SCALE: f32 = 0.15;
const SPYGLASS_BLEND_SPEED: f32 = 9.0;

/// 客户端制图与随身探索仪表状态。只控制渲染视野与读数，绝不修改交互距离。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClientCartography {
    view_zoom: f32,
    spyglass_zoom: f32,
    quick_zoom: f32,
    last_death: Option<(String, [Coord; 3])>,
    table_pos: Option<[Coord; 3]>,
}

impl ClientCartography {
    /// 推进望远镜平滑变焦（0..=1），返回当前视野缩放系数。
    pub fn step_spyglass(&mut self, dt: f32, held: bool) -> f32 {
        self.step_view_zoom(dt, held, false);
        self.fov_scale()
    }

    /// 推进共享视野、手持镜框和快捷望远灵敏度的平滑过渡。
    pub fn step_view_zoom(&mut self, dt: f32, spyglass_held: bool, quick_held: bool) {
        let k = 1.0 - (-SPYGLASS_BLEND_SPEED * dt.max(0.0)).exp();
        blend_zoom(&mut self.view_zoom, spyglass_held || quick_held, k);
        blend_zoom(&mut self.spyglass_zoom, spyglass_held, k);
        blend_zoom(&mut self.quick_zoom, quick_held, k);
    }

    /// 当前望远镜遮罩混合强度（0 未开镜，1 完全拉近）。
    pub fn spyglass_zoom(&self) -> f32 {
        self.spyglass_zoom
    }

    /// 当前视野乘数，平滑插值于 `1.0` 与 [`SPYGLASS_FOV_SCALE`] 之间。
    pub fn fov_scale(&self) -> f32 {
        zoom_scale(self.view_zoom)
    }

    /// 快捷望远使用同一缩放曲线降低转向灵敏度，释放后恢复设置值。
    pub fn quick_zoom_sensitivity(&self) -> f32 {
        zoom_scale(self.quick_zoom)
    }

    /// 记录最近一次死亡的维度与整数格坐标。
    pub fn set_last_death(&mut self, dim: impl Into<String>, pos: [Coord; 3]) {
        self.last_death = Some((dim.into(), pos));
    }

    /// 查询最近一次死亡的维度与整数格坐标。
    pub fn last_death(&self) -> Option<(&str, [Coord; 3])> {
        self.last_death.as_ref().map(|(d, p)| (d.as_str(), *p))
    }

    /// 记录当前打开的制图台世界坐标。
    pub fn set_table_pos(&mut self, pos: Option<[Coord; 3]>) {
        self.table_pos = pos;
    }

    /// 读取当前打开的制图台世界坐标。
    pub fn table_pos(&self) -> Option<[Coord; 3]> {
        self.table_pos
    }
}

fn blend_zoom(value: &mut f32, held: bool, k: f32) {
    let target = if held { 1.0 } else { 0.0 };
    *value += (target - *value) * k;
    if (target - *value).abs() < 0.002 {
        *value = target;
    }
}

fn zoom_scale(zoom: f32) -> f32 {
    1.0 + (SPYGLASS_FOV_SCALE - 1.0) * zoom.clamp(0.0, 1.0)
}

impl crate::game::VoxelGame {
    /// 步进望远镜平滑变焦；仅当主手持有 `spyglass` 且按住右键时拉近焦距。
    pub fn step_spyglass(&mut self, held_key: Option<&str>, use_held: bool, dt: f32) -> f32 {
        self.step_view_zoom(held_key, use_held, false, dt);
        self.spyglass_fov_scale()
    }

    /// 步进两种望远方式，返回快捷望远的转向灵敏度乘数。
    pub fn step_view_zoom(
        &mut self,
        held_key: Option<&str>,
        use_held: bool,
        quick_held: bool,
        dt: f32,
    ) -> f32 {
        let spyglass_held = use_held && held_key == Some(ITEM_SPYGLASS);
        self.cartography
            .step_view_zoom(dt, spyglass_held, quick_held);
        self.cartography.quick_zoom_sensitivity()
    }

    /// 当前望远镜遮罩混合比例（0..=1）。
    pub fn spyglass_zoom(&self) -> f32 {
        self.cartography.spyglass_zoom()
    }

    /// 当前望远镜视野缩放系数（1.0..=`SPYGLASS_FOV_SCALE`）。
    pub fn spyglass_fov_scale(&self) -> f32 {
        self.cartography.fov_scale()
    }

    /// 更新最近一次死亡的维度与坐标（供追溯指南针实时指向）。
    pub fn set_last_death(&mut self, dim: impl Into<String>, pos: [Coord; 3]) {
        self.cartography.set_last_death(dim, pos);
    }

    /// 读取最近一次死亡的维度与坐标。
    pub fn last_death(&self) -> Option<(&str, [Coord; 3])> {
        self.cartography.last_death()
    }

    /// 记录或清除当前打开的制图台坐标。
    pub fn set_cartography_table_pos(&mut self, pos: Option<[Coord; 3]>) {
        self.cartography.set_table_pos(pos);
    }

    /// 读取当前打开的制图台坐标。
    pub fn cartography_table_pos(&self) -> Option<[Coord; 3]> {
        self.cartography.table_pos()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spyglass_blends_smoothly_and_last_death_preserves_64bit_coords() {
        let mut st = ClientCartography::default();
        assert_eq!(st.fov_scale(), 1.0);
        let mid = st.step_spyglass(0.08, true);
        assert!(mid < 1.0 && mid > SPYGLASS_FOV_SCALE);
        for _ in 0..30 {
            st.step_spyglass(0.1, true);
        }
        assert!((st.fov_scale() - SPYGLASS_FOV_SCALE).abs() < 0.01);
        for _ in 0..30 {
            st.step_spyglass(0.1, false);
        }
        assert_eq!(st.spyglass_zoom(), 0.0);
        st.set_last_death("base:overworld", [1_000_000_000, 64, -1_000_000_000]);
        assert_eq!(
            st.last_death(),
            Some(("base:overworld", [1_000_000_000, 64, -1_000_000_000]))
        );
    }
}
