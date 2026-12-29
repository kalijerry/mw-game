//! 掉落物视觉动画与特效触发的纯数据契约。
//!
//! 仅定义跨层共享的值类型与标志位掩码，供平滑外推、动画状态机、
//! 轮廓缓存及双端粒子/阴影渲染共同消费；不包含图形依赖、墙钟或可变状态。

use super::DropShape;
use glam::Quat;

/// 掉落物运动与单步事件位掩码（与模拟层及轻量同步协议逐位对齐）。
pub mod drop_flags {
    /// 贴地或处于支撑面上。
    pub const ON_GROUND: u8 = 1 << 0;
    /// 处于水体或其他流体中。
    pub const IN_FLUID: u8 = 1 << 1;
    /// 本步发生弹跳的单步脉冲。
    pub const BOUNCED: u8 = 1 << 2;
    /// 处于运行期休眠状态。
    pub const SLEEPING: u8 = 1 << 3;
    /// 本步作为合并保留堆的单步脉冲。
    pub const MERGED: u8 = 1 << 4;
}

/// 驱动掉落物平滑与动画状态机的单条纯数据输入。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DropVisualInput {
    /// 掉落物稳定标识。
    pub id: u64,
    /// 底部中心世界坐标（格，64 位浮点）。
    pub pos: [f64; 3],
    /// 当前线速度（格每秒）。
    pub vel: [f32; 3],
    /// 已存活时长（秒）。
    pub age: f32,
    /// 状态与单步事件掩码，见 [`drop_flags`]。
    pub flags: u8,
    /// 本步最高撞击速率（格每秒）。
    pub impact_speed: f32,
    /// 显示外观描述。
    pub shape: DropShape,
    /// 堆叠渲染份数（`1..=5`）。
    pub copies: u8,
    /// 物品数字标识（用于桌面端轮廓缓存，`u32::MAX` 表示未知）。
    pub item_id: u32,
    /// 所在格方块光（`0..=255`）。
    pub block_light: u8,
    /// 所在格天空光（`0..=255`）。
    pub sky_light: u8,
}

/// 影响掉落物表现动画的一次性事件。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DropVisualEvent {
    /// 掉落物被玩家拾取，由表现层按收集者解析飞入终点。
    Collected {
        /// 被拾取的掉落物标识。
        id: u64,
        /// 拾取者的玩家标识。
        collector_id: u64,
        /// 是否由本机玩家拾取。
        is_local_collector: bool,
        /// 拾取时刻的底部中心世界坐标（格，64 位浮点）。
        from_pos: [f64; 3],
        /// 拾取前的外观描述。
        shape: DropShape,
        /// 拾取前的堆叠渲染份数（`1..=5`）。
        copies: u8,
        /// 物品数字标识（用于桌面端轮廓缓存，`u32::MAX` 表示未知）。
        item_id: u32,
        /// 拾取时刻的方块光（`0..=255`）。
        block_light: u8,
        /// 拾取时刻的天空光（`0..=255`）。
        sky_light: u8,
    },
    /// 两堆掉落物合并，`absorbed_id` 并入 `survivor_id`。
    Merged {
        /// 合并后保留的掉落物标识。
        survivor_id: u64,
        /// 合并后消失的掉落物标识。
        absorbed_id: u64,
        /// 合并发生时的世界坐标（格，64 位浮点）。
        pos: [f64; 3],
    },
}

/// 掉落物动画计算后的渲染姿态与阴影参数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DropPose {
    /// 掉落物稳定标识。
    pub id: u64,
    /// 底部中心世界坐标（格，64 位浮点）。
    pub pos: [f64; 3],
    /// 相对 `pos` 的额外竖直悬浮高度（格）。
    pub lift: f32,
    /// 三维旋转四元数。
    pub rot: Quat,
    /// 各轴缩放比例 `[x, y, z]`。
    pub scale: [f32; 3],
    /// 接触阴影贴合的支撑面世界 Y 坐标（格，64 位浮点）。
    pub ground_y: f64,
    /// 接触阴影不透明度（`0.0..=1.0`）。
    pub shadow_alpha: f32,
    /// 显示外观描述。
    pub shape: DropShape,
    /// 堆叠渲染份数（`1..=5`）。
    pub copies: u8,
    /// 物品数字标识（用于桌面端轮廓缓存，`u32::MAX` 表示未知）。
    pub item_id: u32,
    /// 所在格方块光（`0..=255`）。
    pub block_light: u8,
    /// 所在格天空光（`0..=255`）。
    pub sky_light: u8,
    /// 供动画与堆叠偏角复用的稳定随机种子。
    pub seed: u64,
}

/// 掉落物动画输出的纯表现粒子提示（不耦合游戏局特效事件）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DropFxCue {
    /// 落地冲击微尘。
    LandingDust {
        /// 落地接触点世界坐标（格，64 位浮点）。
        pos: [f64; 3],
        /// 冲击强度系数。
        strength: f32,
        /// 取色用的贴图槽位号。
        tile: u16,
    },
    /// 拾取瞬间的闪光提示。
    PickupSparkle {
        /// 拾取点世界坐标（格，64 位浮点）。
        pos: [f64; 3],
        /// 取色用的贴图槽位号。
        tile: u16,
    },
    /// 堆叠合并时的微弹提示。
    MergePop {
        /// 合并发生点世界坐标（格，64 位浮点）。
        pos: [f64; 3],
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_value_traits<T: Copy + Clone + std::fmt::Debug + PartialEq>() {}

    #[test]
    fn drop_flags_match_contract_bits_and_leave_high_bits_clear() {
        assert_eq!(drop_flags::ON_GROUND, 0x01);
        assert_eq!(drop_flags::IN_FLUID, 0x02);
        assert_eq!(drop_flags::BOUNCED, 0x04);
        assert_eq!(drop_flags::SLEEPING, 0x08);
        assert_eq!(drop_flags::MERGED, 0x10);
        let all = drop_flags::ON_GROUND
            | drop_flags::IN_FLUID
            | drop_flags::BOUNCED
            | drop_flags::SLEEPING
            | drop_flags::MERGED;
        assert_eq!(all, 0x1f);
        assert_eq!(all & 0xe0, 0);
    }

    #[test]
    fn visual_contract_types_are_copy_and_keep_f64_precision() {
        assert_value_traits::<DropVisualInput>();
        assert_value_traits::<DropVisualEvent>();
        assert_value_traits::<DropPose>();
        assert_value_traits::<DropFxCue>();

        let far = [99_999_989_760.25_f64, 64.5, -99_999_989_760.75];
        let shape = DropShape::Sprite { tile: 7 };
        let input = DropVisualInput {
            id: 42,
            pos: far,
            vel: [0.5, -1.2, 0.25],
            age: 1.5,
            flags: drop_flags::ON_GROUND | drop_flags::BOUNCED,
            impact_speed: 3.4,
            shape,
            copies: 2,
            item_id: u32::MAX,
            block_light: 12,
            sky_light: 240,
        };
        let pose = DropPose {
            id: input.id,
            pos: input.pos,
            lift: 0.12,
            rot: Quat::IDENTITY,
            scale: [1.0; 3],
            ground_y: 64.0,
            shadow_alpha: 0.45,
            shape: input.shape,
            copies: input.copies,
            item_id: input.item_id,
            block_light: input.block_light,
            sky_light: input.sky_light,
            seed: 9,
        };
        let collected = DropVisualEvent::Collected {
            id: input.id,
            collector_id: 7,
            is_local_collector: true,
            from_pos: input.pos,
            shape: input.shape,
            copies: input.copies,
            item_id: input.item_id,
            block_light: input.block_light,
            sky_light: input.sky_light,
        };
        let cue = DropFxCue::LandingDust {
            pos: far,
            strength: 0.8,
            tile: 7,
        };
        assert_eq!(pose.pos, far);
        assert_eq!(pose.ground_y, 64.0);
        assert!(
            matches!(collected, DropVisualEvent::Collected { from_pos, .. } if from_pos == far)
        );
        assert!(matches!(cue, DropFxCue::LandingDust { pos, .. } if pos == far));
        assert!(matches!(
            DropVisualEvent::Merged { survivor_id: 1, absorbed_id: 2, pos: far },
            DropVisualEvent::Merged { pos, .. } if pos == far
        ));
    }
}
