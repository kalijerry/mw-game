//! 机器与管线面调试规则：自动输出面、禁回灌、输入过滤、限单叠与配置复制卡。
//!
//! 本模块只提供无副作用的纯规则与轻量数据结构，不修改现有 `Machine` 字段布局
//! 或存档格式，单机与联机命令层可共用同一套校验逻辑。

use crate::face_mode::{FaceMode, FACE_STEPS};
use crate::machine::Machine;
use crate::recipe::ItemId;
use crate::recipe_filter::allows_item;
use serde::{Deserialize, Serialize};

/// 单台机器或缓冲仓的六面调试配置。
///
/// `faces` 复用 [`FaceMode`] 的两位打包编码（东、西、上、下、南、北）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaceConfig {
    /// 六面进出打包值，每面两位，与 [`Machine::faces`] 一致。
    pub faces: u16,
    /// 指定的物品与流体自动输出面编号（`0..6`）。
    pub auto_output_face: Option<usize>,
    /// 为 `true` 时拒绝从自动输出面或仅输出面反向输入物料。
    pub forbid_output_backfeed: bool,
    /// 为 `true` 时只允许输入本机当前配方所需的物料。
    pub filter_to_recipe: bool,
    /// 为 `Some(limit)` 时每种输入物料最多保留 `limit` 个，防止单料占满输入槽。
    pub single_stack_limit: Option<u32>,
}

/// 输入面拒绝入料的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputReject {
    /// 面编号超出 `0..6`。
    InvalidFace,
    /// 触发禁回灌：禁止从自动输出面或仅输出面反向输入。
    Backfeed,
    /// 当前面未开启输入方向。
    FaceClosed,
    /// 触发输入过滤：物料不在当前配方允许列表中。
    FilteredOut,
    /// 触发限单叠：当前库存已达单叠上限。
    StackLimitReached,
}

/// 粘贴配置复制卡失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyError {
    /// 目标机器种类与复制卡源机器不兼容。
    IncompatibleKind,
}

impl FaceConfig {
    /// 创建默认配置（所有面双向通行，不启用禁回灌、配方过滤和限单叠）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 从既有机器的六面打包值构建配置。
    pub fn from_faces(faces: u16) -> Self {
        Self {
            faces: faces & 0x0fff,
            ..Self::default()
        }
    }

    /// 读取指定面的进出模式；越界时返回 [`FaceMode::Closed`]。
    pub fn face_mode(&self, face: usize) -> FaceMode {
        if face < FACE_STEPS.len() {
            FaceMode::of(self.faces, face)
        } else {
            FaceMode::Closed
        }
    }

    /// 设置指定面的进出模式；越界时忽略。
    pub fn set_face_mode(&mut self, face: usize, mode: FaceMode) {
        if face < FACE_STEPS.len() {
            let shift = 2 * face;
            self.faces = (self.faces & !(3 << shift)) | ((mode as u16) << shift);
        }
    }

    /// 指定或清除自动输出面。
    ///
    /// 指定 `Some(face)` 时要求 `face < 6`，并将该面设为 [`FaceMode::Out`]；
    /// 越界返回 `false` 且不修改现有配置。
    pub fn set_auto_output_face(&mut self, face: Option<usize>) -> bool {
        match face {
            None => {
                self.auto_output_face = None;
                true
            }
            Some(f) if f < FACE_STEPS.len() => {
                self.auto_output_face = Some(f);
                self.set_face_mode(f, FaceMode::Out);
                true
            }
            Some(_) => false,
        }
    }

    /// 切换“禁止从输出面反向输入”开关，并返回切换后的值。
    pub fn toggle_forbid_output_backfeed(&mut self) -> bool {
        self.forbid_output_backfeed = !self.forbid_output_backfeed;
        self.forbid_output_backfeed
    }

    /// 切换“只接受当前配方所需物料”开关，并返回切换后的值。
    pub fn toggle_filter_to_recipe(&mut self) -> bool {
        self.filter_to_recipe = !self.filter_to_recipe;
        self.filter_to_recipe
    }

    /// 设置或清除单种输入物料的数量上限。
    pub fn set_single_stack_limit(&mut self, limit: Option<u32>) {
        self.single_stack_limit = limit;
    }

    /// 判断 `face` 是否允许输出。
    pub fn can_output(&self, face: usize) -> bool {
        face < FACE_STEPS.len()
            && (self.auto_output_face == Some(face) || self.face_mode(face).gives())
    }

    /// 判断 `face` 是否允许输入（不检查具体物料与数量上限）。
    pub fn can_input(&self, face: usize) -> bool {
        self.validate_input_face(face).is_ok()
    }

    fn validate_input_face(&self, face: usize) -> Result<(), InputReject> {
        if face >= FACE_STEPS.len() {
            return Err(InputReject::InvalidFace);
        }
        let mode = self.face_mode(face);
        let is_output_face = self.auto_output_face == Some(face) || mode == FaceMode::Out;
        if self.forbid_output_backfeed && is_output_face {
            return Err(InputReject::Backfeed);
        }
        if !mode.accepts() {
            return Err(InputReject::FaceClosed);
        }
        Ok(())
    }

    /// 校验从 `face` 输入 `incoming` 个 `item` 的结果，并返回本次可接受的数量。
    ///
    /// - `current_count` 为机器输入槽当前已持有的该物品数量；
    /// - `recipe_allowed` 为当前配方已排序去重的原料物品列表（`None` 表示不限）。
    pub fn check_input(
        &self,
        face: usize,
        item: ItemId,
        current_count: u32,
        incoming: u32,
        recipe_allowed: Option<&[ItemId]>,
    ) -> Result<u32, InputReject> {
        self.validate_input_face(face)?;
        if self.filter_to_recipe && !allows_item(recipe_allowed, item) {
            return Err(InputReject::FilteredOut);
        }
        if let Some(limit) = self.single_stack_limit {
            let room = limit.saturating_sub(current_count);
            if room == 0 {
                return Err(InputReject::StackLimitReached);
            }
            return Ok(incoming.min(room));
        }
        Ok(incoming)
    }

    /// 便捷方法：校验通过时返回本次可入数量，任一规则拒绝时返回 `0`。
    pub fn accepts_input_amount(
        &self,
        face: usize,
        item: ItemId,
        current_count: u32,
        incoming: u32,
        recipe_allowed: Option<&[ItemId]>,
    ) -> u32 {
        self.check_input(face, item, current_count, incoming, recipe_allowed)
            .unwrap_or(0)
    }
}

/// 配置复制卡：快照源机器的种类、配方、面设置与输入过滤规则。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineConfigCard {
    /// 源机器种类标识（用于拒绝跨种类粘贴）。
    pub machine_kind: String,
    /// 源机器选定的配方编号。
    pub recipe_id: Option<u32>,
    /// 源机器的面调试设置快照。
    pub face_config: FaceConfig,
    /// 源机器的配方过滤原料清单快照（已排序去重）。
    pub allowed_inputs: Option<Vec<ItemId>>,
}

impl MachineConfigCard {
    /// 直接从字段构造一张配置复制卡。
    pub fn capture(
        machine_kind: impl Into<String>,
        recipe_id: Option<u32>,
        face_config: FaceConfig,
        mut allowed_inputs: Option<Vec<ItemId>>,
    ) -> Self {
        if let Some(list) = &mut allowed_inputs {
            list.sort_unstable();
            list.dedup();
        }
        Self {
            machine_kind: machine_kind.into(),
            recipe_id,
            face_config,
            allowed_inputs,
        }
    }

    /// 从现有 [`Machine`] 实例与 [`FaceConfig`] 抓取快照。
    pub fn capture_machine(
        machine_kind: impl Into<String>,
        machine: &Machine,
        face_config: FaceConfig,
    ) -> Self {
        let allowed_inputs = machine.allowed_inputs.as_deref().map(<[ItemId]>::to_vec);
        Self::capture(
            machine_kind,
            machine.recipe_choice(),
            face_config,
            allowed_inputs,
        )
    }

    /// 判断本卡片是否可以安全粘贴到 `target_kind` 机器。
    pub fn is_compatible(&self, target_kind: &str) -> bool {
        self.machine_kind == target_kind
    }

    /// 将快照安全粘贴到目标机器与其 [`FaceConfig`]。
    ///
    /// 若 `target_kind` 与源机器不一致，返回 [`CopyError::IncompatibleKind`] 且不修改目标状态。
    pub fn apply_to_machine(
        &self,
        target_kind: &str,
        target: &mut Machine,
        target_config: &mut FaceConfig,
    ) -> Result<(), CopyError> {
        if !self.is_compatible(target_kind) {
            return Err(CopyError::IncompatibleKind);
        }
        *target_config = self.face_config.clone();
        target.set_faces(self.face_config.faces);
        target.set_recipe_choice(self.recipe_id);
        Ok(())
    }
}
