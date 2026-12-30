//! 从 `adapter` 拆出：`deltas`、`machine_model_adapter`。

use super::super::remote::{KIND_TAKE, KIND_WITHDRAW};
use super::*;
use mw_items::ItemStack;
use mw_play::CMD_HAND;
use mw_ui::machine::FaceIo;
use mw_ui::slots::KeyMode;

impl Deltas {
    /// 翻成 (命令种类, 物品编号, 件数)。`before`、`after` 是画这一帧前后鼠标上拿着的那堆：
    /// 少了多少就是从手上放进机器多少，多了多少就是从机器拿到手上多少，带上 [`CMD_HAND`]；
    /// 其余照旧走背包（Shift 点击、一键存入）。
    pub(in super::super) fn commands(
        &self,
        put_kind: u8,
        before: Option<ItemStack>,
        after: Option<ItemStack>,
    ) -> Vec<(u8, u32, u32)> {
        let count =
            |s: Option<ItemStack>, id: u32| s.filter(|s| s.item.0 == id).map_or(0, |s| s.count);
        let mut out = Vec::new();
        let groups = [
            (put_kind, &self.put),
            (KIND_TAKE, &self.took),
            (KIND_WITHDRAW, &self.withdrawn),
        ];
        // 放入排在前面：换手时先把手上的放进去，空出手才接得住换出来的。
        for (kind, list) in groups {
            for &(id, n) in list {
                let (was, now) = (count(before, id), count(after, id));
                let moved = if kind == put_kind {
                    was.saturating_sub(now)
                } else {
                    now.saturating_sub(was)
                };
                let hand = n.min(moved);
                if hand > 0 {
                    out.push((kind | CMD_HAND, id, hand));
                }
                if n > hand {
                    out.push((kind, id, n - hand));
                }
            }
        }
        out
    }
}

impl MachineModel for Adapter {
    fn hand_keys(&self) -> KeyMode {
        match self.shape {
            Shape::Free => KeyMode::Off,
            _ => KeyMode::Paced,
        }
    }

    fn tone(&self) -> Tone {
        self.tone
    }

    fn face_io(&self) -> Option<[FaceIo; 6]> {
        self.faces.map(mw_machine_ui::face_io)
    }

    fn readout(&self) -> Option<String> {
        self.readout.clone()
    }

    fn spec(&self) -> &MachineSpec {
        &self.spec
    }
    fn inv(&self) -> &Inventory {
        &self.slots
    }
    fn inv_mut(&mut self) -> &mut Inventory {
        &mut self.slots
    }
    fn gauge(&self, index: usize) -> (u64, u64) {
        let tank = || self.tank_levels.get(index.checked_sub(2)?).copied();
        self.gauges
            .get(index)
            .copied()
            .or_else(tank)
            .unwrap_or((0, 1))
    }
    fn accepts(&self, slot: usize, item: ItemId) -> bool {
        match self.shape {
            Shape::Machine => slot < self.cells.inputs,
            Shape::Fuel => self.fuels.contains(&item),
            Shape::Free => false,
        }
    }
    fn quick_accepts(&self, slot: usize, item: ItemId) -> bool {
        if !self.accepts(slot, item) {
            return false;
        }
        if self.shape != Shape::Machine {
            return true;
        }
        recipe_allows(self.recipes().as_ref(), item)
            .unwrap_or_else(|| self.ingredients.is_empty() || self.ingredients.contains(&item.0))
    }
    fn ghost(&self, slot: usize) -> Option<ItemId> {
        if self.shape != Shape::Machine {
            return None;
        }
        input_ghost(
            &self.slots,
            self.cells.inputs,
            self.recipes().as_ref(),
            slot,
        )
    }
    fn rows(&self) -> &[String] {
        &self.rows
    }
    fn status(&self) -> Option<String> {
        Some(self.status.clone())
    }
    fn recipes(&self) -> Option<RecipePick> {
        let mut pick = self.pick.clone()?;
        if let Some(c) = self.chosen {
            pick.current = c;
        }
        Some(pick)
    }
    fn choose_recipe(&mut self, choice: Option<u32>) {
        self.chosen = Some(choice);
    }
    fn valve(&self) -> Option<ValveSetting> {
        let mut valve = self.valve?;
        if let Some(v) = self.valve_set {
            valve.now = v;
        }
        Some(valve)
    }
    fn set_valve(&mut self, ml_s: u64) {
        self.valve_set = Some(ml_s);
    }
    fn buttons(&self) -> Vec<String> {
        self.compartment_settings
            .then(|| mw_ui::i18n::tr("play.compartment_tank.settings"))
            .into_iter()
            .collect()
    }
    fn press(&mut self, index: usize) {
        self.edit_compartments = self.compartment_settings && index == 0;
    }
    fn can_cover_hall(&self) -> bool {
        self.hall
    }
    fn is_storage(&self) -> bool {
        self.is_storage
    }
}

impl Adapter {
    /// 画完这一帧后与摆进去时相比的差额。
    pub(in super::super) fn deltas(&self) -> Deltas {
        let diff = |now: BTreeMap<u32, u32>, was: &BTreeMap<u32, u32>, grew: bool| {
            let mut out = Vec::new();
            for (&id, &a) in &now {
                let b = was.get(&id).copied().unwrap_or(0);
                if grew && a > b {
                    out.push((id, a - b));
                } else if !grew && a < b {
                    out.push((id, b - a));
                }
            }
            for (&id, &b) in was {
                if !grew && !now.contains_key(&id) {
                    out.push((id, b));
                }
            }
            out
        };
        let input = match self.shape {
            Shape::Fuel => totals(&self.slots, 0..1),
            _ => totals(&self.slots, 0..self.cells.inputs),
        };
        let Cells { inputs, outputs } = self.cells;
        let output = totals(&self.slots, inputs..inputs + outputs);
        Deltas {
            put: diff(input.clone(), &self.shown_in, true),
            // 油箱格只是中转，没有“存货”可取回。
            withdrawn: if self.shape == Shape::Machine {
                diff(input, &self.shown_in, false)
            } else {
                Vec::new()
            },
            took: diff(output, &self.shown_out, false),
        }
    }
}
