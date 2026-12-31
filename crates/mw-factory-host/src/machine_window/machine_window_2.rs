//! 从 `machine_window` 拆出：`machine_window`。

use super::PowerFeed;
use super::*;

impl FactoryState {
    /// 某位置机器（或发电机）的窗口内容；那里什么都没有为 `None`。`rev` 由宿主传入。
    pub fn machine_window(&self, pos: BlockPos, rev: u64) -> Option<MachineWindow> {
        // 调度台和配套组件有自己的页面，不当普通机器开窗。
        let own = self.dock_view(pos).is_some() || self.is_launch_part(pos);
        if own || self.is_rig_module(pos) {
            return None;
        }
        let ind = &self.industry;
        let name = |id: u32| {
            let items = ind.items();
            ((id as usize) < items.len()).then(|| items.get(mw_items::ItemId(id)).key.clone())
        };
        let stacks = |v: Vec<(u32, u32)>| -> Vec<(String, u32)> {
            v.into_iter()
                .filter_map(|(id, n)| Some((name(id)?, n)))
                .collect()
        };
        let generator = ind.generator_status(pos).map(|g| GeneratorWindow {
            output: (g.output, g.max_output),
            free: g.free,
            fuel: (g.fuel, g.fuel_cap),
            fuel_items: g
                .fuel_items
                .iter()
                .filter_map(|(id, e)| Some((name(*id)?, *e)))
                .collect(),
        });
        let diagnosis = ind.shop.diagnose(pos);
        let choice = ind.read_machine(pos, |m| m.recipe_choice()).flatten();
        let fluid = |id: u32| ind.fluid_key(id).unwrap_or_default().to_owned();
        // 投的料能做出几种东西时，缺料提示让位给“先选配方”。
        let must_pick = ind.shop.must_pick_at(pos);
        let unpicked = choice.is_none() && must_pick;
        let diagnosis = diagnosis.filter(|d| !(unpicked && matches!(d, Diagnosis::Missing(_))));
        let (state, reason, reason_item, missing) = match diagnosis {
            None | Some(Diagnosis::NoRecipe) => {
                let recipes = ind.shop.recipes_at(pos);
                let sink = !recipes.is_empty()
                    && recipes.iter().all(|r| {
                        r.outputs.is_empty() && r.fluids.outputs.is_empty() && !r.fluids.source
                    });
                let code = if sink {
                    SINK_EMPTY_IDLE
                } else if unpicked {
                    PICK_RECIPE_IDLE
                } else {
                    self.bare_reason(pos)
                };
                (WindowState::Idle, code, None, vec![])
            }
            Some(Diagnosis::Running) => {
                let drifting = ind.read_machine(pos, |m| m.drifting()) == Some(true);
                let drift = drifting.then_some((UNSTEADY_IDLE, None));
                let (code, note) = drift.or_else(|| self.cold_note(pos)).unwrap_or((0, None));
                (WindowState::Running, code, note, vec![])
            }
            Some(Diagnosis::NoPower(w)) => {
                let mut code = wait_code(w, |i| ind.link_kind(i));
                // 挨着水轮或风机还没电：那架没在转，或者正带着别的机器。
                if code == 3 && ind.shop.factory.cables.touches_source(pos) {
                    code = 9;
                }
                if matches!(code, 3 | 9) && ind.waits_for_hand(pos) {
                    code = HAND_SIEVE;
                }
                // 1 过压、2 档位不符：把要几档、接的几档一起带给窗口。
                let mut note = matches!(code, 1 | 2)
                    .then(|| ind.voltage_note(pos))
                    .flatten();
                // 接了线却不通：线上有低于这条线电压档的电缆。
                if let Some(weak) = matches!(code, 3 | 9)
                    .then(|| ind.weak_cable_note(pos))
                    .flatten()
                {
                    (code, note) = (WEAK_CABLE_WAIT, Some(weak));
                }
                (WindowState::Paused, code, note, vec![])
            }
            Some(Diagnosis::TierTooLow) => (WindowState::Idle, 2, None, vec![]),
            Some(Diagnosis::Missing(list)) => {
                let rows = list
                    .into_iter()
                    .filter_map(|s| {
                        let (key, is_fluid) = match s.what {
                            Resource::Item(i) => (name(i)?, false),
                            Resource::Fluid(f) => (fluid(f), true),
                        };
                        Some(MissingRow {
                            key,
                            fluid: is_fluid,
                            have: s.have,
                            need: s.need,
                        })
                    })
                    .collect();
                (WindowState::Idle, 3, None, rows)
            }
            Some(Diagnosis::OutputBlocked(i)) => (WindowState::Idle, 4, name(i), vec![]),
            Some(Diagnosis::FluidBlocked(f)) => (WindowState::Idle, 5, Some(fluid(f)), vec![]),
            Some(Diagnosis::TankOccupied(f)) => (WindowState::Idle, 13, Some(fluid(f)), vec![]),
            Some(Diagnosis::Switched) => (WindowState::Idle, self.switched(pos), None, vec![]),
            Some(Diagnosis::Crowded) => (WindowState::Idle, CROWDED_IDLE, None, vec![]),
            Some(Diagnosis::Unsteady) => (WindowState::Idle, UNSTEADY_IDLE, None, vec![]),
            Some(Diagnosis::Unserved) => {
                let starved = self.cold.reading(pos).filter(|r| r.permille == 0);
                let cold = starved.and_then(|_| self.cold_note(pos));
                let (code, part) = match self.beam_reason(pos) {
                    Some(code) => (code, None),
                    None => cold.unwrap_or_else(|| self.unserved_reason(pos)),
                };
                (WindowState::Idle, code, part, vec![])
            }
        };
        let machine = ind.read_machine(pos, |m| {
            let progress = m
                .batches()
                .first()
                .map_or((0, 0), |b| (b.progress_ms, b.duration_ms));
            (
                progress,
                m.energy_used(),
                stacks(m.input.items()),
                stacks(m.output.items()),
            )
        });
        let meter = ind.shop.factory.meter_power(pos).map(|power| MeterReadout {
            power,
            totals: self.meter_log.totals(pos),
            health: self.meter_log.health(&ind.shop.factory, ind.now_ms(), pos),
        });
        let now = ind.now_ms();
        let outages = self.outage.recent(pos, now).map(|list| {
            list.into_iter()
                .map(|e| OutageRow {
                    age_ms: now.saturating_sub(e.at_ms),
                    pos: e.pos,
                    blackout: e.reason == OutageReason::Blackout,
                })
                .collect()
        });
        let pumped = self.pumped_at(pos);
        let bare = machine.is_none() && generator.is_none() && meter.is_none();
        if bare && outages.is_none() && pumped.is_none() {
            return None;
        }
        let fluids = |v: &[(u32, u32)]| {
            v.iter()
                .map(|&(f, n)| (ind.fluid_key(f).unwrap_or_default().to_owned(), n))
                .collect()
        };
        let available_recipes = ind.shop.recipes_at(pos);
        let recipes: Vec<RecipeRow> = available_recipes
            .iter()
            .map(|r| RecipeRow {
                id: r.id,
                inputs: stacks(r.inputs.iter().map(|&(i, n)| (i, n)).collect()),
                outputs: stacks(r.outputs.iter().map(|&(i, n)| (i, n)).collect()),
                fluid_inputs: fluids(&r.fluids.inputs),
                fluid_outputs: fluids(&r.fluids.outputs),
            })
            .collect();
        let needs = available_recipes
            .iter()
            .any(|r| r.modes.iter().any(|m| m.power > 0));
        let feed = match ind.shop.factory.power_feed(pos) {
            _ if !needs => PowerFeed::Unneeded,
            mw_machine::Feed::Cable => PowerFeed::Cable,
            mw_machine::Feed::Drive => PowerFeed::Drive,
            // 没接传动的筛分台是手筛的，用不着动力条。
            mw_machine::Feed::Nothing if ind.is_sieve(pos) => PowerFeed::Unneeded,
            mw_machine::Feed::Nothing => PowerFeed::Loose,
        };
        let choice = ind.read_machine(pos, |m| m.recipe_choice()).flatten();
        let faces = ind.read_machine(pos, |m| m.faces()).unwrap_or(0);
        // 发电设备没有机器诊断，按出力和停转原因给状态；其余读数件闲置且不给原因。
        // 有出力却没有配方的设备（蒸汽机）按出力说运行中；没有任何配方的件只说空闲。
        let (state, reason) = match (&machine, ind.generator_status(pos)) {
            (Some(_), Some(g)) if g.output > 0 && recipes.is_empty() => source_state(&g),
            // 进出料口也是机器，但没有配方可选：只说空闲。
            (Some(_), _) if recipes.is_empty() && (state, reason) == (WindowState::Idle, 1) => {
                (state, NO_RECIPE_IDLE)
            }
            (Some(_), _) => (state, reason),
            (None, Some(g)) => source_state(&g),
            (None, None) if recipes.is_empty() => (WindowState::Idle, NO_RECIPE_IDLE),
            (None, None) => (state, 0),
        };
        // 发电机说没人用电时，先看是不是出线的电缆档位太低。
        let weak = (generator.is_some() && (state, reason) == (WindowState::Idle, 12))
            .then(|| ind.weak_cable_note(pos))
            .flatten();
        let reason = weak.as_ref().map_or(reason, |_| WEAK_CABLE_IDLE);
        let reason_item = weak.or(reason_item);
        // 大堆芯不在合格的反应堆厂房里时限了功率，让玩家知道为什么。
        let (state, reason) = plant_reason(&self.powerplants, pos).unwrap_or((state, reason));
        let reason_item = missing_part(&self.powerplants, pos).or(reason_item);
        let oil = ind.well_shortfall(pos);
        let oil = oil.filter(|_| state == WindowState::Running);
        let reason = oil.as_ref().map_or(reason, |_| crate::OIL_SHORT);
        let reason_item = oil.or(reason_item);
        let steam = ind.steam_sent(pos);
        let (state, reason, reason_item) = match steam {
            0 => (state, reason, reason_item),
            ml => (
                WindowState::Running,
                crate::STEAM_EXTRACTING,
                Some(ml.to_string()),
            ),
        };
        let (reason, reason_item) = if (state, reason) == (WindowState::Running, 0) {
            // 现有批次继续运行，回水诊断只针对下一批。
            self.process
                .particle_array_return_block(pos, &available_recipes, must_pick)
                .and_then(|id| ind.fluid_key(id))
                .map_or((reason, reason_item), |key| {
                    (
                        MachineWindow::PARTICLE_ARRAY_RETURN_BLOCKED,
                        Some(key.to_owned()),
                    )
                })
        } else {
            (reason, reason_item)
        };
        let (reason, reason_item) = self
            .forming_reason(pos)
            .map_or((reason, reason_item), |(code, detail)| (code, Some(detail)));
        let (progress, energy, inputs, outputs) = machine.unwrap_or_default();
        let (process, assembly) = self
            .process_window(pos)
            .map_or((None, None), |(window, assembly)| (Some(window), assembly));
        let (progress, state, reason, reason_item, feed) = self
            .process
            .deposit_extractor_progress(pos)
            .map_or((progress, state, reason, reason_item, feed), |extractor| {
                let (state, reason) = if extractor.powered {
                    (WindowState::Running, 0)
                } else if extractor.blocked.is_some() {
                    (WindowState::Idle, 4)
                } else if extractor.timing.1 > 0 {
                    (WindowState::Paused, 3)
                } else {
                    (WindowState::Idle, 0)
                };
                (
                    extractor.timing,
                    state,
                    reason,
                    extractor.blocked.and_then(name),
                    PowerFeed::Loose,
                )
            });
        let (state, reason) = self.structure_hold(pos, process.as_ref(), unpicked, (state, reason));
        let (reason, reason_item, missing) =
            assembly_override(assembly, state, (reason, reason_item, missing));
        let feed = match (&process, feed) {
            (Some(p), PowerFeed::Loose)
                if p.formed && p.ports.iter().any(|port| port.kind == 4) && p.stall != 3 =>
            {
                PowerFeed::Cable
            }
            _ => feed,
        };
        let mut window = MachineWindow {
            rev,
            state,
            reason,
            reason_item: reason_item.unwrap_or_default(),
            missing,
            progress,
            energy,
            inputs,
            outputs,
            generator,
            recipes,
            choice,
            must_pick,
            feed,
            valve: crate::valve::range(&self.powerplants, &ind.shop.factory, pos),
            meter,
            outages,
            pumped,
            faces,
            tanks: ind.side_tanks(pos),
            page: Vec::new(),
            process,
        };
        self.describe_compartment_tank(pos, &mut window);
        Some(window)
    }
}
