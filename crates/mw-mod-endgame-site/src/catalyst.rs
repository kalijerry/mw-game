//! 催化熔炉站点：结构成形后建立单元，能量口登记成电网端子，拆散时状态按控制器位置保留。

use crate::catalyst_client::Forges;
use crate::catalyst_row::{CatalystIds, CatalystWait, Row};
use mw_endgame::catalyst_milestones::{Node, Nodes, NODE_COST};
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_power::ChargeMode;
use mw_structure::catalyst_forge_blueprint as blueprint;
use mw_structure::gyro_forge_blueprint::GYRO_FORGE_CONTROLLER;
use mw_structure::Formed;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};
use std::collections::{BTreeMap, BTreeSet};

/// 本模块在电网端子里的名字。
const OWNER: &str = "catalyst_forge";

/// 一座成形熔炉的读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatalystReading {
    /// 是否有在制批次。
    pub running: bool,
    /// 完工批数。
    pub batches: u32,
    /// 汇聚度百分数；没装汇聚阵列时为 `None`。
    pub focus: Option<u8>,
    /// 没开工的原因。
    pub wait: Option<CatalystWait>,
    /// 累计喂入的催化液（毫升）。里程碑按它和完工批数算点。
    pub fed_ml: u64,
    /// 点了哪些节点、满汇聚开过多久。
    pub nodes: Nodes,
    /// 炉内已装的再生槽数（0 表示不开启炉内再生）。
    pub regen_units: u32,
    /// 在制批数。
    pub in_flight: usize,
    /// 炉内尚未再生的残液（毫升）。
    pub residue_ml: u64,
    /// 累计完成的原初合金批数（用于 `Medal::Primal`）。
    pub primal_batches: u32,
}

impl CatalystReading {
    /// 已得的里程碑点数。
    pub fn points(&self) -> u32 {
        self.nodes.earned(u64::from(self.batches), self.fed_ml)
    }

    /// 这个节点现在能不能点上或退掉。
    pub fn can_toggle(&self, node: Node) -> bool {
        self.nodes.has(node) || self.points() >= self.nodes.spent() + NODE_COST
    }
}

/// 没成形时保留的状态。
#[derive(Clone)]
pub(crate) struct Kept {
    pub unit: Vec<u8>,
    pub settled: u32,
    pub owed: u32,
    pub smelt: u8,
}

/// 催化熔炉站点。
pub struct CatalystSite {
    /// 小炉和大炉（三轴天仪）的控制器。
    pub(crate) controllers: Vec<BlockId>,
    giant: Option<BlockId>,
    /// 口方块到它在 [`Row::hatches`] 里的序号。
    hatches: BTreeMap<BlockId, usize>,
    energy: BTreeMap<BlockId, u8>,
    array: Option<BlockId>,
    regenerator: Option<BlockId>,
    coils: BTreeMap<BlockId, u8>,
    pub(crate) tracked: BTreeSet<BlockPos>,
    /// 上次更新时结构变化到第几次。
    pub(crate) seen: Option<u64>,
    pub(crate) forges: Forges,
    pub(crate) pending: BTreeMap<BlockPos, Kept>,
}

impl CatalystSite {
    /// 把熔炉客户端装进同一座工厂。
    pub fn install(factory: &mut Factory, blocks: &dyn BlockRegistry, ids: CatalystIds) -> Self {
        let forges = Forges {
            ids: std::sync::Arc::new(ids),
            ..Forges::default()
        };
        factory.plant.add_client(Box::new(forges.clone()));
        let id = |n: &str| blocks.lookup(n);
        // 顺序与 catalyst_row 里的口序号一致。
        let hatches = [
            blueprint::CATALYST_ITEM_IN,
            blueprint::CATALYST_ITEM_OUT,
            blueprint::CATALYST_FLUID_IN,
            blueprint::CATALYST_RESIDUE_OUT,
        ];
        Self {
            controllers: [blueprint::CATALYST_CONTROLLER, GYRO_FORGE_CONTROLLER]
                .into_iter()
                .filter_map(id)
                .collect(),
            giant: id(GYRO_FORGE_CONTROLLER),
            hatches: hatches
                .into_iter()
                .enumerate()
                .filter_map(|(i, n)| Some((id(n)?, i)))
                .collect(),
            energy: [6, 7]
                .into_iter()
                .filter_map(|n| Some((id(&blueprint::catalyst_energy_port_name(n))?, n)))
                .collect(),
            array: id(blueprint::CATALYST_ARRAY),
            regenerator: id(blueprint::CATALYST_REGENERATOR),
            coils: [6, 7]
                .into_iter()
                .filter_map(|n| Some((id(&blueprint::catalyst_coil_name(n))?, n)))
                .collect(),
            tracked: BTreeSet::new(),
            seen: None,
            forges,
            pending: BTreeMap::new(),
        }
    }

    /// 换掉它会改变熔炉读数的方块：控制器、口、线圈、阵列和再生槽。
    pub(crate) fn minds(&self, block: BlockId) -> bool {
        self.controllers.contains(&block)
            || self.hatches.contains_key(&block)
            || self.energy.contains_key(&block)
            || self.coils.contains_key(&block)
            || self.array == Some(block)
            || self.regenerator == Some(block)
    }

    /// 蓝图 JSON，方块表缺方块时为空。
    pub fn blueprints(blocks: &dyn BlockRegistry) -> Vec<String> {
        blueprint::catalyst_forge_blueprints(blocks)
    }

    /// 某座熔炉（按控制器位置）的读数。没有成形返回 `None`。
    pub fn reading(&self, pos: BlockPos) -> Option<CatalystReading> {
        let rows = self.forges.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.get(&pos).map(|r| CatalystReading {
            running: r.unit.forge().in_flight() > 0,
            batches: r.unit.forge().done,
            focus: (r.unit.forge().converge_array).then(|| (r.unit.focus_permille() / 10) as u8),
            wait: r.wait,
            fed_ml: r.unit.forge().consumed_ml,
            nodes: r.unit.nodes(),
            regen_units: r.unit.forge().regen_units,
            in_flight: r.unit.forge().in_flight(),
            residue_ml: r.unit.forge().residue_ml,
            primal_batches: r.primal_batches,
        })
    }

    /// 返回 `(是否完成催化洁净闭环, 是否完成原初合金批次)` 供勋章判定。
    pub fn medal_flags(&self) -> (bool, bool) {
        let rows = self.forges.rows.read().unwrap_or_else(|e| e.into_inner());
        let clean = rows.values().any(|r| {
            let f = r.unit.forge();
            f.done >= 1 && f.in_flight() == 0 && f.residue_ml == 0
        });
        let primal = rows.values().any(|r| r.primal_batches >= 1);
        (clean, primal)
    }

    /// `pos` 处是不是某座成形熔炉的料口或液口。
    pub fn is_hatch(&self, pos: BlockPos) -> bool {
        let rows = self.forges.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.values()
            .any(|r| r.hatches.iter().any(|h| h.is_at(pos)))
    }

    /// 点上或退掉 `pos` 处熔炉的一个节点。
    pub fn toggle_node(&mut self, pos: BlockPos, node: Node) -> bool {
        let mut rows = self.forges.rows.write().unwrap_or_else(|e| e.into_inner());
        rows.get_mut(&pos).is_some_and(|r| r.unit.toggle_node(node))
    }

    pub(crate) fn refresh(
        &mut self,
        factory: &mut Factory,
        world: &dyn BlockAccess,
        removed: &BTreeSet<BlockPos>,
        formed: impl Fn(BlockPos) -> Option<Formed>,
    ) {
        let mut rows = self.forges.rows.write().unwrap_or_else(|e| e.into_inner());
        // 控制器被拆掉，炉里的状态随它一起没了。
        for pos in removed {
            rows.remove(pos);
            self.pending.remove(pos);
        }
        let mut keep = BTreeSet::new();
        let mut want = Vec::new();
        for &pos in &self.tracked {
            let Some(info) = formed(pos) else { continue };
            keep.insert(pos);
            let mut hatches = [None; 4];
            let mut power = None;
            for &(p, _) in &info.ports {
                let Some(block) = world.block(p) else {
                    continue;
                };
                if let Some(&i) = self.hatches.get(&block) {
                    hatches[i] = Some(p);
                }
                if let Some(&tier) = self.energy.get(&block) {
                    power = Some((p, tier));
                }
            }
            let (mut array, mut regen_units, mut coil) = (false, 0u32, None);
            for block in info.cells.iter().filter_map(|&p| world.block(p)) {
                array |= Some(block) == self.array;
                if Some(block) == self.regenerator {
                    regen_units = regen_units.saturating_add(1);
                }
                // 混用时按最低的那块算。
                if let Some(&tier) = self.coils.get(&block) {
                    coil = Some(coil.map_or(tier, |low: u8| low.min(tier)));
                }
            }
            let row = rows.entry(pos).or_insert_with(|| {
                let mut row = Row::new(power.map_or(6, |(_, t)| t));
                row.unit.set_array(array);
                row.unit.set_regen_units(regen_units);
                if let Some(kept) = self.pending.remove(&pos) {
                    if let Err(e) = row.unit.restore(&kept.unit) {
                        eprintln!("存档里 {pos:?} 的催化熔炉读不出，按新建处理：{e}");
                    }
                    (row.settled, row.owed, row.smelt) = (kept.settled, kept.owed, kept.smelt);
                }
                row
            });
            row.unit.set_array(array);
            row.installed_regen = regen_units;
            row.refresh_regen();
            // 区块流出时读不到线圈，保留原来的档位。
            row.coil = coil.unwrap_or(row.coil);
            let giant = self.giant.is_some() && world.block(pos) == self.giant;
            row.set_body(giant);
            for (hatch, at) in row.hatches.iter_mut().zip(hatches) {
                // 区块流出时读不到口方块，保留原来记下的位置。
                if at.is_some() {
                    hatch.set(at);
                }
            }
            if let Some((p, tier)) = power {
                // 零容量、不漏电的储能当电网节点锚，熔炉自己只做负载。
                let store = SiteKind::Store {
                    capacity: 0,
                    leak: 0,
                    charge: ChargeMode::FreeOnly,
                };
                let spec = SiteSpec {
                    tier,
                    width: 1,
                    priority: 0,
                    kind: store,
                };
                want.push((pos, p, spec));
            }
        }
        // 暂时不成形的炉把状态记下来，修好后接着走。
        let gone: Vec<BlockPos> = rows.keys().copied().filter(|p| !keep.contains(p)).collect();
        for pos in gone {
            if let Some(row) = rows.remove(&pos) {
                self.pending.insert(
                    pos,
                    Kept {
                        unit: row.unit.snapshot(),
                        settled: row.settled,
                        owed: row.owed,
                        smelt: row.smelt,
                    },
                );
            }
        }
        let terminals: Vec<(BlockPos, SiteSpec)> =
            want.iter().map(|&(_, p, spec)| (p, spec)).collect();
        factory.set_site_terminals_for(OWNER, &terminals);
        for (pos, p, _) in want {
            if let Some(row) = rows.get_mut(&pos) {
                row.index = factory.power.site_store(p);
            }
        }
    }

    /// 口机器晚于结构出现（读档、区块加载）时据位置补接句柄。
    pub fn relink(&mut self, factory: &Factory) {
        let mut rows = self.forges.rows.write().unwrap_or_else(|e| e.into_inner());
        for row in rows.values_mut() {
            for hatch in &mut row.hatches {
                hatch.relink(factory);
            }
        }
    }
}
