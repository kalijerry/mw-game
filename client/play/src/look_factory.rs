//! 工厂玩法包的准星信息行：机器状态、进度、能耗、槽位与储罐液体摘要。

use crate::game::VoxelGame;
use crate::look_extra::LookLine;
use crate::look_remote::Content;
use crate::window_text::{progress_text, status_text};
use mw_factory_host::{MachineWindow, SideTank};
use mw_items::ItemRegistry;
use mw_world::BlockPos;

/// 已登记液体的本地化名。
pub(crate) fn fluid_name(key: &str) -> Option<String> {
    let lang_key = format!("play.fluid.{key}");
    let name = crate::i18n::tr(&lang_key);
    (name != lang_key).then_some(name)
}

/// 机器上要显示的流体罐：标签键、序号、液体、现量、容量。
pub(crate) fn item_name(items: &ItemRegistry, key: &str) -> String {
    items
        .id(key)
        .and_then(|id| crate::dropped::item_def(items, id.0))
        .map_or_else(|| key.to_owned(), crate::i18n::item_def_name)
}

/// 限产中的采石机缺什么。
fn quarry_text(q: mw_factory_host::QuarryCard) -> String {
    let key = match (q.no_fan, q.no_pump) {
        (true, true) => "play.quarry.no_fan_no_pump",
        (true, false) => "play.quarry.no_fan",
        _ => "play.quarry.no_pump",
    };
    crate::i18n::tr(key)
}

impl VoxelGame {
    /// 机器窗口的状态行，和准星信息、联机窗口用同一套原因；那里没有机器为 `None`。
    pub fn machine_status(&self, pos: BlockPos, items: &ItemRegistry) -> Option<String> {
        let w = self.machine_window(pos)?;
        Some(self.window_status(&w, items))
    }

    /// 单机读一台机器的窗口内容；那里没有机器为 `None`。联机的内容由服务端给。
    pub fn machine_window(&self, pos: BlockPos) -> Option<MachineWindow> {
        let factory = self.dim.simulation.state().factory.as_ref()?;
        factory.machine_window(pos, 0)
    }

    /// 窗口内容里的状态行。
    pub fn window_status(&self, w: &MachineWindow, items: &ItemRegistry) -> String {
        status_text(w, &|key| item_name(items, key))
    }

    /// 单机读计量表、断电记录仪或蓄能站的窗口内容；都不是为 `None`。
    pub fn readout_window(&self, pos: BlockPos) -> Option<crate::MachineWindow> {
        let factory = self.dim.simulation.state().factory.as_ref()?;
        (factory.industry.is_meter(pos)
            || factory.is_outage_recorder(pos)
            || factory.pumped_at(pos).is_some())
        .then(|| factory.machine_window(pos, 0))?
    }

    /// 只读读取机器的准星摘要行；工厂未启用或模块停用时返回空列表。
    pub(crate) fn factory_machine_lines(
        &self,
        pos: BlockPos,
        items: &ItemRegistry,
    ) -> Vec<LookLine> {
        // 服务端回的窗口内容优先：联机端没有本机的机器域，不能先按它判空。
        match self.looked_content(pos) {
            Some(Content::Machine(w)) => return self.window_lines(w, items),
            Some(Content::Quarry(q)) => return vec![LookLine::brief(quarry_text(*q))],
            Some(Content::Probe(p)) => return crate::look_probe::probe_lines(p, items),
            _ => {}
        }
        Vec::new()
    }

    /// 贴了读数件的机器、储罐或箱子：现量、容量与百分比。
    pub(crate) fn factory_readout_line(&mut self, pos: BlockPos) -> Option<LookLine> {
        let (value, capacity) = match &self.remote_life {
            Some(life) => {
                let (_, stock) = life.looked.readout.filter(|(at, _)| *at == pos)?;
                stock.or_else(|| self.held_stock(pos))?
            }
            None => {
                let industry = &self.dim.simulation.state().factory.as_ref()?.industry;
                if !industry.covers.shows_readout(pos) {
                    return None;
                }
                let machine = industry.machine_stock(pos);
                machine.or_else(|| self.held_stock(pos))?
            }
        };
        let shown = mw_logistics::logistics_machine_covers_later::readout(value, capacity);
        let [value, cap, percent] = [shown.value, capacity, shown.percent].map(|n| n.to_string());
        Some(LookLine::brief(crate::i18n::tr_args(
            "play.factory.readout",
            &[("value", &value), ("cap", &cap), ("percent", &percent)],
        )))
    }

    /// 储罐的液体摘要：种类和量。
    pub(crate) fn factory_tank_lines(&mut self, pos: BlockPos) -> Vec<LookLine> {
        if let Some(Content::Tank(t)) = self.looked_content(pos) {
            return t
                .cells
                .get(usize::from(t.at))
                .map(|c| {
                    let name = c.fluid.as_deref().map(fluid_label);
                    tank_line(name, c.amount.into(), c.capacity.into())
                })
                .into_iter()
                .collect();
        }
        Vec::new()
    }
}

/// 有译名时“名字加完整 id”，没有只写 id。
fn fluid_label(key: &str) -> String {
    match fluid_name(key) {
        Some(name) => crate::i18n::tr_args("play.fluid.named", &[("name", &name), ("key", key)]),
        None => format!("base:{key}"),
    }
}

/// 输入罐、输出罐各自从 1 编号。
fn numbered(tanks: &[SideTank]) -> impl Iterator<Item = (bool, usize, &SideTank)> {
    let mut count = [0usize; 2];
    tanks.iter().map(move |t| {
        let n = &mut count[usize::from(t.output)];
        *n += 1;
        (t.output, *n, t)
    })
}

impl VoxelGame {
    fn held_stock(&mut self, pos: BlockPos) -> Option<(u32, u32)> {
        if let Some(Content::Tank(t)) = self.looked_content(pos) {
            let cell = t.cells.get(usize::from(t.at))?;
            return Some((cell.amount, cell.capacity));
        }
        crate::factory_state::chest_fill(self.chest_at(pos)?)
    }
}

/// 储罐那一行：空罐只写容量。
fn tank_line(name: Option<String>, amount: u64, cap: u64) -> LookLine {
    let cap_s = cap.to_string();
    let text = match name {
        Some(name) => crate::i18n::tr_args(
            "play.factory.tank_amount",
            &[
                ("name", &name),
                ("amount", &amount.to_string()),
                ("cap", &cap_s),
            ],
        ),
        None => crate::i18n::tr_args("play.factory.tank_empty", &[("cap", &cap_s)]),
    };
    LookLine::brief(text)
}

impl VoxelGame {
    fn window_lines(&self, w: &MachineWindow, items: &ItemRegistry) -> Vec<LookLine> {
        let item_name = |key: &str| item_name(items, key);
        let mut rows = vec![LookLine::brief(status_text(w, &item_name))];
        rows.extend(
            crate::window_text::pumped_lines(w)
                .into_iter()
                .map(LookLine::detail),
        );
        rows.extend(
            crate::window_text::meter_lines(w)
                .into_iter()
                .map(LookLine::detail),
        );
        if w.meter.is_some() || w.outages.is_some() || w.pumped.is_some() {
            return rows;
        }
        rows.extend(progress_text(w).map(LookLine::detail));
        if let Some(g) = &w.generator {
            let (now, max) = (g.output.0.to_string(), g.output.1.to_string());
            rows.push(LookLine::detail(crate::i18n::tr_args(
                "play.factory.gen_output",
                &[("now", &now), ("max", &max)],
            )));
            if !g.free {
                let (fuel, cap) = ((g.fuel.0 / 1000).to_string(), (g.fuel.1 / 1000).to_string());
                rows.push(LookLine::detail(crate::i18n::tr_args(
                    "play.factory.gen_fuel",
                    &[("fuel", &fuel), ("cap", &cap)],
                )));
            }
        }
        let energy_s = (w.energy / 1000).to_string();
        rows.push(LookLine::detail(crate::i18n::tr_args(
            "play.factory.energy",
            &[("energy", &energy_s)],
        )));
        let stacks = |tag_key: &str, v: &[(String, u32)]| -> Vec<LookLine> {
            let tag = crate::i18n::tr(tag_key);
            v.iter()
                .map(|(key, n)| {
                    let (name, count) = (item_name(key), n.to_string());
                    LookLine::detail(crate::i18n::tr_args(
                        "play.factory.slot_row",
                        &[("tag", &tag), ("name", &name), ("count", &count)],
                    ))
                })
                .collect()
        };
        rows.extend(stacks("play.factory.slot_in", &w.inputs));
        rows.extend(stacks("play.factory.slot_out", &w.outputs));
        for (output, n, t) in numbered(&w.tanks) {
            let tag = crate::i18n::tr(if output {
                "play.factory.tank_out"
            } else {
                "play.factory.tank_in"
            });
            let name = if t.fluid.is_empty() {
                crate::i18n::tr("play.factory.empty")
            } else {
                fluid_label(&t.fluid)
            };
            let (n, amount, cap) = (n.to_string(), t.amount.to_string(), t.capacity.to_string());
            rows.push(LookLine::detail(crate::i18n::tr_args(
                "play.factory.tank_row",
                &[
                    ("tag", &tag),
                    ("n", &n),
                    ("name", &name),
                    ("amount", &amount),
                    ("cap", &cap),
                ],
            )));
        }
        rows.extend(crate::quick_machine::face_summary(w.faces).map(LookLine::detail));
        rows
    }
}
