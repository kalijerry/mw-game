//! 掉落物嵌入实心方块时的挤出脱困占位模块（后续由流体与挤出子单实装）。

use crate::drops::ItemDrop;
use crate::physics::Field;

/// 检测并尝试将嵌入实心方块的掉落物挤出；占位阶段保持既有行为，固定返回 `false`。
pub(crate) fn depenetrate(_d: &mut ItemDrop, _field: &dyn Field) -> bool {
    false
}
