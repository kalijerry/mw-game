//! 机器界面的数据模型特征 `MachineModel`。

use mw_items::{Inventory, ItemId};

use crate::machine_recipe::RecipePick;
use crate::machine_spec::MachineSpec;
use crate::machine_status::Tone;
use crate::machine_valve::ValveSetting;
use crate::slots::KeyMode;

/// 只读文字行的行高（像素）。
pub const ROW_HEIGHT: f32 = 16.0;

/// 机器窗口上某个面的物品通行状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceIo {
    /// 可以进料和出料。
    Both,
    /// 只可以进料。
    In,
    /// 只可以出料。
    Out,
    /// 关闭进出。
    Closed,
}

/// 设备对界面的全部要求。槽位下标对应 `inv()` 的格下标。
pub trait MachineModel {
    fn spec(&self) -> &MachineSpec;
    fn inv(&self) -> &Inventory;
    fn inv_mut(&mut self) -> &mut Inventory;
    /// 第 i 个量表的 (当前值, 上限)。
    fn gauge(&self, index: usize) -> (u64, u64);
    /// 这一格是否接受该物品，例如燃料格只收燃料。
    fn accepts(&self, _slot: usize, _item: ItemId) -> bool {
        true
    }
    /// Shift 点击要不要自动放进这一格。手动摆放仍按 [`MachineModel::accepts`]；
    /// 加工设备只收用得上的料，别的物品留在背包和快捷栏之间挪。
    fn quick_accepts(&self, slot: usize, item: ItemId) -> bool {
        self.accepts(slot, item)
    }
    /// 窗口上是否显示“整理”按钮。箱子这类纯存放的容器返回 true。
    fn sortable(&self) -> bool {
        false
    }
    /// 指着机器格按数字键、副手键、丢弃键怎么执行。
    fn hand_keys(&self) -> KeyMode {
        if self.sortable() {
            KeyMode::Now
        } else {
            KeyMode::Off
        }
    }
    /// 窗口内容区逐行显示的只读文字（每行高 [`ROW_HEIGHT`]）；默认没有。
    fn rows(&self) -> &[String] {
        &[]
    }
    /// 标题栏右侧的一行状态文字，例如“运转中”或“停摆：电量不足”。默认没有。
    fn status(&self) -> Option<String> {
        None
    }
    /// 状态条色块的性质。
    fn tone(&self) -> Tone {
        Tone::Quiet
    }
    /// 按东、西、上、下、南、北顺序给出只读的物品通行状态。
    /// 没有面状态可展示的设备返回 `None`。
    fn face_io(&self) -> Option<[FaceIo; 6]> {
        None
    }
    /// 机器区下方的一行读数（用时、产出、功率）；返回 `Some` 的机器一直返回，窗口据此留行。
    fn readout(&self) -> Option<String> {
        None
    }
    /// 空着的这一格该放什么，窗口画一个淡影。
    fn ghost(&self, _slot: usize) -> Option<ItemId> {
        None
    }
    /// 这一格是否已禁用（例如自动合成器中锁闭的空槽位）。
    fn slot_disabled(&self, _slot: usize) -> bool {
        false
    }
    /// 空手右键点击空机器格时尝试切换禁用状态；返回 `true` 表示设备已接管本次点击。
    fn toggle_slot_disabled(&mut self, _slot: usize) -> bool {
        false
    }
    /// 配方按钮旁的小按钮（最多三个）的文字。
    fn buttons(&self) -> Vec<String> {
        Vec::new()
    }
    /// 玩家点了第几个小按钮。
    fn press(&mut self, _index: usize) {}
    /// 这台机器的配方选项；没有可选配方的设备返回 `None`，窗口上就没有配方按钮。
    fn recipes(&self) -> Option<RecipePick> {
        None
    }
    /// 玩家点了配方按钮：`None` 为自动。设备落实选择，窗口不管结果。
    fn choose_recipe(&mut self, _choice: Option<u32>) {}
    /// 进汽阀设定（大型汽轮机）；没有的设备返回 `None`，窗口上就没有阀门按钮。
    fn valve(&self) -> Option<ValveSetting> {
        None
    }
    /// 玩家点了阀门按钮：新的进汽量（毫升/秒）。设备落实，窗口不管结果。
    fn set_valve(&mut self, _ml_s: u64) {}
    /// 标题栏右侧是否显示“补盖厂房”按钮（已成形、有配套厂房可补盖的设备返回 `true`）。
    fn can_cover_hall(&self) -> bool {
        false
    }
    /// 并行在制批次数（大于 1 时在工艺条旁绘制多批次微指示点）。
    fn active_batches(&self) -> usize {
        0
    }
    /// 是否为储能柜/抽水蓄能站等高对比分段电量条模式。
    fn is_storage(&self) -> bool {
        false
    }
    /// 净充放电速率（正值为充入、负值为放出、零为静置；非储能设备返回 `None`）。
    fn power_flow(&self) -> Option<i64> {
        None
    }
    /// 燃料/油箱竖条悬停时附加的剩余燃烧预估说明。
    fn fuel_burn_hint(&self) -> Option<String> {
        None
    }
}
