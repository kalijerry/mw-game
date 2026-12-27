//! 装在管件节点上的实物件：传输节点的提速件，调度节点的扩位件和模块。
//!
//! 设置改动前后的件数由这里算出，扣还背包在 `mw_actions::factory`；节点被拆时掉出来。

use crate::configure::Parsed;
use crate::configure_route::Route;
use crate::Industry;
use mw_machine::Dropped;
use mw_mod_factory::Kind;
use mw_mod_logistics::site::{Module, Plug, BASE_SLOTS, MAX_KITS};
use mw_world::{BlockPos, WorldEvent};

const BOOST: &str = "transfer_boost_kit";
const SLOT: &str = "route_slot_kit";

fn item_of(plug: &Plug) -> String {
    match plug {
        Plug::Core(Module::Receive { .. }) => "route_mod_receive".into(),
        Plug::Core(Module::Supply { .. }) => "route_mod_supply".into(),
        Plug::Core(Module::Maintain { .. }) => "route_mod_maintain".into(),
        Plug::Core(Module::Desk) => "route_mod_desk".into(),
        Plug::Extract { tier, .. } => format!("route_mod_extract_t{tier}"),
        Plug::Sweep => "route_mod_sweep".into(),
        Plug::Terminus { .. } => "route_mod_terminus".into(),
    }
}

fn boosts(n: u8) -> Vec<String> {
    vec![BOOST.to_owned(); usize::from(n)]
}

/// 扩位件排在前面，之后是按插入顺序的模块。
fn route_items(slot_kits: usize, plugs: &[Plug]) -> Vec<String> {
    let mut out = vec![SLOT.to_owned(); slot_kits];
    out.extend(plugs.iter().map(item_of));
    out
}

impl Industry {
    /// 这格节点上现在装着的实物件；不是节点为空。
    pub fn installed_modules(&self, cell: BlockPos) -> Vec<String> {
        let pipes = self.pipes();
        if pipes.is_node(cell) {
            boosts(pipes.node_kits(cell))
        } else if pipes.is_route(cell) {
            route_items(pipes.route_kits(cell), &pipes.route_plugs(cell))
        } else {
            Vec::new()
        }
    }

    /// 这次操作前后节点上的实物件；操作与实物件无关时为 `None`。
    pub(crate) fn module_change(
        &self,
        cell: BlockPos,
        kind: Kind,
        spec: &str,
    ) -> Option<(Vec<String>, Vec<String>)> {
        let pipes = self.pipes();
        let after = match kind {
            Kind::Use if pipes.is_node(cell) => {
                boosts((pipes.node_kits(cell) + 1) % (MAX_KITS + 1))
            }
            Kind::Configure => match self.parse_config(spec).ok()? {
                Parsed::Node(n) if pipes.is_node(cell) => boosts(n.min(MAX_KITS)),
                Parsed::Route(op) if pipes.is_route(cell) => self.route_after(cell, &op)?,
                _ => return None,
            },
            _ => return None,
        };
        Some((self.installed_modules(cell), after))
    }

    fn route_after(&self, cell: BlockPos, op: &Route) -> Option<Vec<String>> {
        let pipes = self.pipes();
        let (kits, mut plugs) = (pipes.route_kits(cell), pipes.route_plugs(cell));
        Some(match op {
            Route::Clear => Vec::new(),
            Route::Kits(n) => route_items(*n, &plugs),
            Route::Add(p) => {
                plugs.push(p.clone());
                route_items(kits, &plugs)
            }
            Route::Del(i) => {
                (*i < plugs.len()).then(|| plugs.remove(*i))?;
                route_items(kits, &plugs)
            }
            Route::Program(node) => route_items(node.slots() - BASE_SLOTS, node.plugs()),
            Route::Order(..) => return None,
        })
    }

    /// 本批事件里会被拆掉的节点上的件，要在管网处理事件之前取。
    pub(crate) fn modules_at_risk(&self, events: &[WorldEvent]) -> Vec<(BlockPos, Vec<String>)> {
        let cells = events.iter().filter_map(|e| match *e {
            WorldEvent::BlockChanged { pos, old, new } if old != new => Some(pos),
            _ => None,
        });
        cells
            .map(|pos| (pos, self.installed_modules(pos)))
            .filter(|(_, items)| !items.is_empty())
            .collect()
    }

    /// 管网处理完事件后，节点确实没了的那些件掉出来。
    pub(crate) fn drop_modules(&self, risk: Vec<(BlockPos, Vec<String>)>) -> Vec<Dropped> {
        let id = |key: &String| self.items().id(key).map(|i| (i.0, 1));
        risk.into_iter()
            .filter(|(pos, _)| self.installed_modules(*pos).is_empty())
            .map(|(pos, keys)| Dropped {
                pos,
                items: keys.iter().filter_map(id).collect(),
                fluids: Vec::new(),
            })
            .collect()
    }
}
