//! 农耕宿主的单格交互规则（开垦、种植、收获、堆肥与拆除）；自 `rules.rs` 拆分以控制单文件规模。

use super::crops::{crop_of_id, visual_stage, FieldCrop, FIELD_CROPS};
use super::data::cell_arg;
use super::rules::{CropDrops, FarmHost};
use super::site::pos_of;
use crate::Pos;
use mw_crops::PlotState;
use mw_world::BlockPos;

impl FarmHost {
    /// 开垦：撤销旧状态再开垦，水源缓存与读数清掉。
    pub fn till(&mut self, pos: BlockPos, now: u64) {
        self.history.remove(&pos);
        self.book.cache.remove(&pos);
        self.site.forget(pos);
        let _ = self.run(now, format!("untill {}", cell_arg(pos)));
        let _ = self.run(now, format!("till {}", cell_arg(pos)));
    }

    /// 别处（例如种植装置）已经把作物方块放到 `above`：下面的耕地还没记作物时按此刻种下。
    pub fn adopt(&mut self, above: BlockPos, seed: &str, now: u64) {
        let soil = BlockPos::new(above.x, above.y - 1, above.z);
        if self.crop_at(soil).is_some() {
            return;
        }
        if let Some(crop) = crate::host::crop_of_seed(seed) {
            self.till(soil, now);
            self.plant_crop(soil, crop, now);
        }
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

    /// 某块地此刻应显示的外观阶段。
    pub(super) fn shown_stage(&self, pos: Pos, stage: u8) -> u8 {
        let crop = self.farm.crop_id_at(pos).and_then(|id| crop_of_id(&id));
        crop.map_or(stage, |c| visual_stage(stage, c.stages))
    }

    /// 收获：调用前须已 [`Self::refresh`] 到此刻。模块按此刻水源和降雨结算，
    /// 余量入仓后立刻取出。成功时返回收获物件数（至少 1）。
    pub fn harvest(&mut self, pos: BlockPos, now: u64) -> Option<u32> {
        let crop = self.crop_at(pos)?;
        let produce = crop.produce;
        let resistance = self.traits_at(pos)?.resist;
        let ripe = self
            .cell(pos)
            .is_some_and(|c| c.state == Some(PlotState::Mature));
        let bonus = u32::from(ripe && self.site.bountiful(pos));
        self.farm
            .run(now, &format!("harvest {}", cell_arg(pos)))
            .ok()?;
        let stock = self.farm.output(produce);
        if stock > 0 {
            let _ = self.farm.run(now, &format!("take {produce} {stock}"));
        }
        let last = self.history.get(&pos).copied();
        let repeat = last.filter(|(id, _)| *id == crop.id).map_or(0, |(_, n)| n);
        self.history.insert(pos, (crop.id, (repeat + 1).min(3)));
        let count = mw_crops::field_yield(stock as u32, resistance, repeat, last.is_some());
        Some(count + bonus)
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
        if state == Some(PlotState::Mature) || stage == 4 {
            CropDrops {
                produce: 2 + u32::from(self.site.bountiful(farm_pos)),
                seeds: 2,
            }
        } else {
            CropDrops {
                produce: 0,
                seeds: 1,
            }
        }
    }

    /// 拆除耕地：撤销耕地。返回该格原本有植株（上方的作物方块要一并移除并掉种子）。
    pub fn break_farmland(&mut self, pos: BlockPos, now: u64) -> Option<bool> {
        let cell = self.cell(pos)?;
        self.history.remove(&pos);
        let _ = self.run(now, format!("untill {}", cell_arg(pos)));
        self.book.cache.remove(&pos);
        self.site.forget(pos);
        Some(cell.state.is_some())
    }
}
