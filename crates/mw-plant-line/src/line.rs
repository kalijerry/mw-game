//! 一间厂房的整体推进。

use std::collections::{BTreeMap, BTreeSet};

use mw_machine::Recipe;

use crate::group::{DeviceKey, Group, GroupId};
use crate::ledger::{add, flow, take, Ledger, Port, Res, Stock};
use crate::progress::progress;

/// 游戏刻长度。
pub const TICK_MS: u64 = 50;

/// 本段游戏时间内由调用方给出的条件。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Conditions {
    /// 可用电力（单位每秒）。
    pub power: u64,
    /// 允许开工的工位组与单批实际产出；未列出的组不开新批，在制批次照常。
    /// 产出为空表示按配方标称。
    pub open: BTreeMap<GroupId, Vec<(Res, u64)>>,
    /// 出料口外面堵着的货：留在待发里，不耽误别的货出门。
    pub held: BTreeSet<Res>,
    /// 在制批次每刻比平时多推进的毫秒数；用电按刻算，不随它变。
    pub extra_ms: u64,
}

/// 一间厂房的工位组与物料账。
#[derive(Clone, Debug, Default)]
pub struct Line {
    pub(crate) groups: BTreeMap<GroupId, Group>,
    /// 物料账。
    pub ledger: Ledger,
    /// 入口合计吞吐。
    pub intake: Port,
    /// 出口合计吞吐。
    pub output: Port,
    /// 每种产物的出库缓冲上限，按件；流体按 [`Res::per_piece`] 折算。
    pub buffer: u64,
    /// 厂内有工位组要用的料。产出这些料时直接进库存，不走出料口。
    pub(crate) consumed: BTreeSet<Res>,
    /// 停着的设备要用的料：眼下没有工位组要，也不送出厂。
    held: BTreeSet<Res>,
    /// 共用工位上一批做的是哪份配方，按型号记。
    pub(crate) last: BTreeMap<String, u32>,
    /// 各型号设备累计少出的件数。
    pub(crate) lost: BTreeMap<String, u64>,
    intake_credit: u64,
    output_credit: u64,
    remainder_ms: u64,
    pub(crate) tick: u64,
}

impl Line {
    /// 空厂房。
    pub fn new(intake: Port, output: Port, buffer: u64) -> Self {
        Self {
            intake,
            output,
            buffer,
            ..Self::default()
        }
    }

    pub(crate) fn counters(&self) -> [u64; 4] {
        [
            self.intake_credit,
            self.output_credit,
            self.remainder_ms,
            self.tick,
        ]
    }

    pub(crate) fn set_counters(&mut self, v: [u64; 4]) {
        [
            self.intake_credit,
            self.output_credit,
            self.remainder_ms,
            self.tick,
        ] = v;
    }

    /// 各型号设备累计少出（按首个产物算）的件数，没出过废品的不列。
    pub fn losses(&self) -> impl Iterator<Item = (&str, u64)> {
        self.lost.iter().map(|(model, &n)| (model.as_str(), n))
    }

    /// 读取工位组。
    pub fn group(&self, id: &GroupId) -> Option<&Group> {
        self.groups.get(id)
    }

    /// 全部工位组。
    pub fn groups(&self) -> impl Iterator<Item = (&GroupId, &Group)> {
        self.groups.iter()
    }

    /// 这个组开下一批还缺的料，按投料编号排；料够或没有这个组时是空的。
    pub fn short(&self, id: &GroupId) -> impl Iterator<Item = Res> + '_ {
        let have = |res| self.ledger.stock.get(&res).copied().unwrap_or(0);
        let inputs = self.groups.get(id).into_iter().flat_map(Group::inputs);
        inputs.filter(move |&(res, k)| have(res) < k).map(|i| i.0)
    }

    /// 厂里有设备在产这种料。
    pub fn makes(&self, res: Res) -> bool {
        let mut groups = self.groups.values();
        groups.any(|g| g.nominal_outputs().iter().any(|&(made, _)| made == res))
    }

    /// 厂里有设备要用这种料，停着的也算；这样的料留在厂里，不从出料口走。
    pub fn uses(&self, res: Res) -> bool {
        self.consumed.contains(&res)
    }

    /// 交给入口。
    pub fn offer(&mut self, res: Res, n: u64) {
        add(&mut self.ledger.inbound, res, n);
    }

    /// 接过别处交来的实物：厂内有工位组要的进库存，其余等着出厂。
    pub fn absorb(&mut self, goods: Stock) {
        for (res, n) in goods {
            let to = match self.consumed.contains(&res) {
                true => &mut self.ledger.stock,
                false => &mut self.ledger.ready,
            };
            add(to, res, n);
        }
    }

    /// 宿主取走已交付的货。
    pub fn collect(&mut self, res: Res, n: u64) {
        take(&mut self.ledger.delivered, res, n);
    }

    /// 装一台设备。坐标已在任何组中时先移走。配方取第 `mode` 档速度。
    pub fn add_device(
        &mut self,
        at: DeviceKey,
        model: &str,
        recipe: &Recipe,
        mode: usize,
    ) -> Result<GroupId, &'static str> {
        let chosen = recipe
            .modes
            .get(mode)
            .copied()
            .filter(|_| recipe.is_valid());
        let chosen = chosen.ok_or("配方缺少有效的速度档")?;
        self.remove_device(at);
        let id = GroupId {
            model: model.to_owned(),
            recipe: recipe.id,
        };
        let group = self.groups.entry(id.clone()).or_insert_with(|| Group {
            recipe: recipe.clone(),
            mode: chosen,
            devices: Default::default(),
            running: Vec::new(),
            setup_ms: 0,
        });
        group.devices.insert(at);
        self.consumed.extend(group.inputs().map(|(res, _)| res));
        Ok(id)
    }

    /// 同一台设备换一份配方（换组）。和拆了再装的区别是料先留着：新的一组多半还要它。
    pub fn move_device(
        &mut self,
        at: DeviceKey,
        model: &str,
        recipe: &Recipe,
        mode: usize,
    ) -> Result<GroupId, &'static str> {
        self.detach(at);
        let id = self.add_device(at, model, recipe, mode);
        self.release_unused();
        id
    }

    /// 拆一台设备：台数减一，仅当在制批数超过台数时撤销一批。
    pub fn remove_device(&mut self, at: DeviceKey) -> bool {
        let groups = self.groups.len();
        let found = self.detach(at);
        if self.groups.len() < groups {
            self.release_unused();
        }
        found
    }

    /// 把设备从它那一组拿出来，组空了就删掉；料不动。
    fn detach(&mut self, at: DeviceKey) -> bool {
        let mut found = false;
        for group in self.groups.values_mut() {
            if group.devices.remove(&at) {
                group.trim(&mut self.ledger.stock, &mut self.ledger.reserved);
                found = true;
            }
        }
        self.groups.retain(|_, g| !g.devices.is_empty());
        self.trim_pools();
        found
    }

    /// 给一组工位换节拍和用电：在做的批次退料，料留在厂里接着用。没有这一组就什么都不做。
    pub fn retune(&mut self, id: &GroupId, recipe: &Recipe, mode: usize) {
        let chosen = recipe.modes.get(mode).copied();
        let Some(chosen) = chosen.filter(|_| recipe.is_valid()) else {
            return;
        };
        let Some(group) = self.groups.get_mut(id) else {
            return;
        };
        let devices = std::mem::take(&mut group.devices);
        group.trim(&mut self.ledger.stock, &mut self.ledger.reserved);
        group.devices = devices;
        (group.recipe, group.mode) = (recipe.clone(), chosen);
    }

    /// 有设备还摆着、只是停了：它们要用的料照样留在厂里，重新开起来接着用。每次给全。
    pub fn hold(&mut self, held: BTreeSet<Res>) {
        if self.held != held {
            self.held = held;
            self.release_unused();
        }
    }

    /// 重算厂内还用得上的料；没有工位组再要的库存改从出料口送走。
    fn release_unused(&mut self) {
        let inputs = self.groups.values().flat_map(Group::inputs);
        let inputs = inputs.map(|(res, _)| res);
        let left: BTreeSet<Res> = inputs.chain(self.held.iter().copied()).collect();
        for &res in self.consumed.difference(&left) {
            if let Some(n) = self.ledger.stock.remove(&res) {
                add(&mut self.ledger.ready, res, n);
            }
        }
        self.consumed = left;
    }

    /// 推进 `ms` 毫秒游戏时间；不足一刻的部分留到下次。
    pub fn advance(&mut self, ms: u64, conditions: &Conditions) {
        self.remainder_ms += ms;
        while self.remainder_ms >= TICK_MS {
            self.remainder_ms -= TICK_MS;
            self.step(conditions);
        }
    }

    fn step(&mut self, conditions: &Conditions) {
        let ledger = &mut self.ledger;
        flow(
            &mut ledger.inbound,
            &mut ledger.stock,
            self.intake,
            &BTreeSet::new(),
            &mut self.intake_credit,
            TICK_MS,
        );
        self.start(conditions);
        progress(
            &mut self.groups,
            &mut self.ledger,
            &self.consumed,
            &mut self.lost,
            conditions.power,
            TICK_MS + conditions.extra_ms,
        );
        let ledger = &mut self.ledger;
        flow(
            &mut ledger.ready,
            &mut ledger.delivered,
            self.output,
            &conditions.held,
            &mut self.output_credit,
            TICK_MS,
        );
        self.tick += 1;
    }
}
