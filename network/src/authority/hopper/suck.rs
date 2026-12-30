//! 漏斗吸取正上方（及上方非整格/非不透明块上）世界掉落物的事务规划。
//!
//! 规则：
//! - 严格遵守信号锁定（`halted`）与 400ms 周期（本周期已从上方容器拉取的漏斗不再重复吸物）；
//! - 仅读取本维度外层空间且冷却归零（`delay <= 0`）的掉落堆；
//! - 通过 [`DropsDomain`] 核对并生成绝对余量，与容器差量同日志原子提交，绝不刷物或丢物。

use crate::authority::act_views::{stack_of, DropsSnap};
use crate::authority::block_table::WalkBoxes;
use crate::authority::state::AuthorityState;
use mw_coord::Coord;
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_containers::hopper::{can_suck_drop_above, spout, HopperMove};
use mw_mod_containers::{Chest, ContainersStage, Write};
use mw_mod_drops::{DropsDomain, DropsSnapshot, DropsStage, Intent, DROPS_ID};
use mw_runtime::action::Domain;
use mw_world::{BlockPos, ChunkPos, LocalPos, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

/// 漏斗吸物盒的竖直下边界（相对于漏斗格底面，米）。
const SUCK_MIN_Y: f64 = 0.5;
/// 漏斗吸物盒的竖直上边界（覆盖正上方整格及非整格方块顶面上的掉落物，米）。
const SUCK_MAX_Y: f64 = 2.05;

/// 吸物规划结果：补充到容器差量、掉落物绝对余量差量与画面搬运记录。
pub(super) struct SuckPlan {
    pub(super) drops: DropsStage,
    pub(super) moves: Vec<HopperMove>,
}

/// 读取当前格的方块是否同时为实心、不透明且整格填充（会阻挡漏斗吸物）。
fn blocks_suction<'a>(
    st: &AuthorityState,
    names: &impl Fn([Coord; 3]) -> Option<&'a str>,
    above: [Coord; 3],
) -> bool {
    let Some(name) = names(above) else {
        return true;
    };
    let Some(id) = st.catalog.block_table.id(name) else {
        return name != "base:air";
    };
    let opaque = crate::authority::block_table::reference()
        .ok()
        .and_then(|r| {
            let rid = mw_world::BlockRegistry::lookup(r, name)?;
            Some(mw_world::BlockRegistry::is_opaque(r, rid))
        })
        .unwrap_or(name != "base:air");
    let opaque_solid = opaque && st.catalog.block_table.is_solid(id);
    if !opaque_solid {
        return false;
    }
    let Some((_, snap)) = st
        .world
        .snapshot_of::<crate::authority::terrain::TerrainSnapshot>(
            crate::authority::terrain::TERRAIN_ID,
        )
    else {
        return true;
    };
    let view = BoxView(&snap.chunks);
    let full = matches!(
        st.catalog
            .block_table
            .walk_boxes(&view, BlockPos::new(above[0], above[1], above[2])),
        WalkBoxes::Full
    );
    !can_suck_drop_above(name, full)
}

struct BoxView<'a>(&'a BTreeMap<ChunkPos, mw_world::Chunk>);

impl mw_world::BlockAccess for BoxView<'_> {
    fn block(&self, p: BlockPos) -> Option<mw_world::BlockId> {
        let c = ChunkPos::new(
            p.x.div_euclid(mw_coord::coord(CHUNK_SIZE)),
            p.y.div_euclid(mw_coord::coord(CHUNK_SIZE)),
            p.z.div_euclid(mw_coord::coord(CHUNK_SIZE)),
        );
        let l = LocalPos::new(
            p.x.rem_euclid(mw_coord::coord(CHUNK_SIZE)) as u8,
            p.y.rem_euclid(mw_coord::coord(CHUNK_SIZE)) as u8,
            p.z.rem_euclid(mw_coord::coord(CHUNK_SIZE)) as u8,
        );
        self.0.get(&c).map(|chunk| chunk.get(l))
    }
}

/// 在 `slots` 中计算最多还能塞入多少件 `stack`。
fn space_for_stack(slots: &[Option<ItemStack>], stack: &ItemStack, items: &ItemRegistry) -> u32 {
    let cap = items.max_stack(stack.item);
    slots
        .iter()
        .map(|s| match s {
            Some(cur) if cur.same_kind(stack) => cap.saturating_sub(cur.count),
            None => cap,
            _ => 0,
        })
        .fold(0u32, u32::saturating_add)
}

/// 把 `stack` 优先补齐同种再填入空槽，返回实际放入件数。
fn insert_stack(slots: &mut [Option<ItemStack>], stack: ItemStack, items: &ItemRegistry) -> u32 {
    let cap = items.max_stack(stack.item);
    let mut left = stack.count;
    for s in slots.iter_mut().flatten() {
        if left == 0 {
            break;
        }
        if s.same_kind(&stack) {
            let add = left.min(cap.saturating_sub(s.count));
            s.count += add;
            left -= add;
        }
    }
    for slot in slots.iter_mut() {
        if left == 0 {
            break;
        }
        if slot.is_none() {
            let add = left.min(cap);
            *slot = Some(stack.with_count(add));
            left -= add;
        }
    }
    stack.count - left
}

fn draft_slots(
    st: &AuthorityState,
    stage: &ContainersStage,
    pos: [Coord; 3],
) -> Option<Vec<Option<ItemStack>>> {
    if let Some(Write::Image(image)) = stage.write(pos) {
        let items = st.chests.items();
        let mut out = Vec::with_capacity(image.len());
        for slot in image {
            let Some((key, count)) = slot else {
                out.push(None);
                continue;
            };
            let item = items.id(&key.item)?;
            let mut s = ItemStack::new(item, *count);
            let data: mw_items::ItemData = key.data.iter().cloned().collect();
            s.data = items.intern_data(data);
            out.push(Some(s));
        }
        return Some(out);
    }
    Some(st.chests.containers.get(pos)?.slots().to_vec())
}

impl AuthorityState {
    /// 为本周期未锁定且未从容器拉取的漏斗规划吸取正上方世界掉落物。
    pub(super) fn plan_hopper_drop_sucks(
        &self,
        at: u64,
        hoppers: &[[Coord; 3]],
        pulled: &BTreeSet<[Coord; 3]>,
        stops: &BTreeMap<u64, BTreeSet<[Coord; 3]>>,
        stage: &mut ContainersStage,
    ) -> SuckPlan {
        let mut plan = SuckPlan {
            drops: DropsStage::default(),
            moves: Vec::new(),
        };
        let Some((drops_rev, snap)) = self.world.snapshot_of::<DropsSnapshot>(DROPS_ID) else {
            return plan;
        };
        if snap.drops.is_empty() {
            return plan;
        }
        let Ok(names) = self.block_names_near() else {
            return plan;
        };
        let dim = self.route.cur_dim.as_str();
        let items = self.chests.items();
        let mut claimed = BTreeSet::<u64>::new();
        for &pos in hoppers {
            if pulled.contains(&pos) || stops.get(&at).is_some_and(|s| s.contains(&pos)) {
                continue;
            }
            if names(pos).and_then(spout).is_none() {
                continue;
            }
            let above = [pos[0], pos[1] + 1, pos[2]];
            if blocks_suction(self, &names, above) {
                continue;
            }
            let Some(mut slots) = draft_slots(self, stage, pos) else {
                continue;
            };
            let (min_x, max_x) = (pos[0] as f64, pos[0] as f64 + 1.0);
            let (min_z, max_z) = (pos[2] as f64, pos[2] as f64 + 1.0);
            let (min_y, max_y) = (pos[1] as f64 + SUCK_MIN_Y, pos[1] as f64 + SUCK_MAX_Y);
            for drop in &snap.drops {
                if claimed.contains(&drop.id) || drop.delay > 0.0 || drop.count == 0 {
                    continue;
                }
                let loc = snap.location_of(drop.id);
                if loc.space.is_some() || loc.dim != dim {
                    continue;
                }
                if drop.pos[0] < min_x
                    || drop.pos[0] > max_x
                    || drop.pos[2] < min_z
                    || drop.pos[2] > max_z
                    || drop.pos[1] < min_y
                    || drop.pos[1] > max_y
                {
                    continue;
                }
                let Some(pile) = stack_of(drop, &self.catalog.items, items) else {
                    continue;
                };
                let Some(item_id) = items.id(&pile.key.item) else {
                    continue;
                };
                let mut stack = ItemStack::new(item_id, pile.count);
                let data: mw_items::ItemData = pile.key.data.iter().cloned().collect();
                stack.data = items.intern_data(data);
                let fit = space_for_stack(&slots, &stack, items);
                if fit == 0 {
                    continue;
                }
                let want = pile.count.min(fit);
                let drops_view = DropsSnap::new(Some(pile), drops_rev);
                let intent = Intent::Take {
                    id: drop.id,
                    max: want,
                    expect: Some(drops_rev),
                };
                let Ok(checked) = DropsDomain::check(&drops_view, &intent) else {
                    continue;
                };
                if DropsDomain::apply(&drops_view, &mut plan.drops, &checked.plan).is_err() {
                    continue;
                }
                let taken = insert_stack(&mut slots, stack.with_count(want), items);
                debug_assert_eq!(taken, want);
                let chest = Chest::from_slots(slots, items.clone());
                stage.put(pos, Write::Image(chest.keyed()));
                claimed.insert(drop.id);
                plan.moves.push(HopperMove {
                    hopper: pos,
                    from: above,
                    to: pos,
                    item: item_id,
                });
                break;
            }
        }
        plan
    }
}
