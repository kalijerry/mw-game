//! [`FarmHost`] 的露天作物：种植、收获、拆除，以及作物表阶段到外观阶段的换算。

use super::crops::{crop_of_id, visual_stage, FieldCrop, FIELD_CROPS};
use super::data::cell_arg;
use super::rules::{CropDrops, FarmHost};
use super::site::pos_of;
use crate::Pos;
use mw_world::BlockPos;

impl FarmHost {
    /// 某块地此刻应显示的外观阶段。
    pub(super) fn shown_stage(&self, pos: Pos, stage: u8) -> u8 {
        let crop = self.farm.crop_id_at(pos).and_then(|id| crop_of_id(&id));
        crop.map_or(stage, |c| visual_stage(stage, c.stages))
    }

    /// 种小麦，见 [`Self::plant_crop`]。
    pub fn plant_cell(&mut self, pos: BlockPos, now: u64) {
        self.plant_crop(pos, &FIELD_CROPS[0], now);
    }

    /// 种植：宿主已把阶段 1 方块放上去并扣了种子。随后须 [`Self::refresh`] 该格。
    pub fn plant_crop(&mut self, pos: BlockPos, crop: &FieldCrop, now: u64) {
        let arg = cell_arg(pos);
        let _ = self.run(now, format!("clear {arg}"));
        let _ = self.run(now, format!("plant {arg} base:crop_{}", crop.id));
    }

    /// 该耕地上种着哪种作物。
    pub fn crop_at(&self, pos: BlockPos) -> Option<&'static FieldCrop> {
        crop_of_id(&self.farm.crop_id_at(pos_of(pos))?)
    }

    /// 收获：调用前须已 [`Self::refresh`] 到此刻。模块按此刻水源和降雨结算，
    /// 余量入仓后立刻取出。成功时返回收获物件数（至少 1）。
    pub fn harvest(&mut self, pos: BlockPos, now: u64) -> Option<u32> {
        let produce = self.crop_at(pos)?.produce;
        self.farm
            .run(now, &format!("harvest {}", cell_arg(pos)))
            .ok()?;
        let stock = self.farm.output(produce);
        if stock > 0 {
            let _ = self.farm.run(now, &format!("take {produce} {stock}"));
        }
        Some((stock as u32).max(1))
    }

    /// 堆肥：种着作物且养分不满时补四分之一。返回是否用掉了一份。
    pub fn feed(&mut self, pos: BlockPos, now: u64) -> bool {
        let hungry = self
            .cell(pos)
            .is_some_and(|c| c.state.is_some() && c.nutrient < 100);
        hungry && self.run(now, format!("feed {}", cell_arg(pos)))
    }

    /// 拆除作物方块（阶段 `stage` 来自方块名）：清除植株，成熟时多掉。
    pub fn break_crop(&mut self, crop_pos: BlockPos, stage: u8, now: u64) -> CropDrops {
        let farm_pos = crop_pos.offset([0, -1, 0]);
        let state = self.cell(farm_pos).and_then(|c| c.state);
        if state.is_some() {
            let _ = self.run(now, format!("clear {}", cell_arg(farm_pos)));
        }
        if state == Some(mw_crops::PlotState::Mature) || stage == 4 {
            CropDrops {
                produce: 2,
                seeds: 2,
            }
        } else {
            CropDrops {
                produce: 0,
                seeds: 1,
            }
        }
    }
}
