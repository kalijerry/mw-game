//! 从 `adapter` 拆出：`deltas`、`machine_model_adapter`。

use super::*;

impl MachineModel for Adapter {
    fn tone(&self) -> Tone {
        self.tone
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
