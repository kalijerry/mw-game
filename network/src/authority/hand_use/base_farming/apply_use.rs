//! 纯底座农耕右键动作执行：生成地形与玩家背包/耐久阶段差量，以及堆肥桶待决变更。

use super::plan_use::{id_of, player_stage, PendingCompost};
use super::BaseUse;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::wildlife::physics_view::{Cells, PhysicsBlocks};
use anyhow::{Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_coord::Coord;
use mw_mod_player::Op;
use mw_mod_voxel_sim::apply_bone_meal;
use mw_runtime::action::ResKey;
use mw_session::PlayerId;
use mw_world::AIR;
use std::sync::Arc;

fn is_water_name(name: &str) -> bool {
    name == "base:water" || name.starts_with("base:water_")
}

fn check_side_water(views: &BaseViews<'_>, names: &[String], pos: [Coord; 3]) -> bool {
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .any(|(dx, dz)| {
            let p = [pos[0].saturating_add(dx), pos[1], pos[2].saturating_add(dz)];
            views
                .terrain
                .block(p)
                .and_then(|b| names.get(b.0 as usize))
                .is_some_and(|n| is_water_name(n))
        })
}

/// 将已通过瞄准与权限校验的 [`BaseUse`] 转换为待提交的 [`BaseStages`]。
pub(super) fn apply_action(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    creative: bool,
    pos: [Coord; 3],
    now: u64,
    action: BaseUse,
) -> Result<Option<BaseStages>> {
    let names = &st.catalog.block_names;
    let above = [pos[0], pos[1].saturating_add(1), pos[2]];
    let below = [pos[0], pos[1].saturating_sub(1), pos[2]];
    let mut stages = BaseStages::default();
    let take_one = |item: &str| {
        if creative {
            Vec::new()
        } else {
            vec![Op::Take {
                key: ResKey::plain(item.to_owned()),
                count: 1,
            }]
        }
    };

    match action {
        BaseUse::Till => {
            if views.terrain.block(above) != Some(AIR) {
                return Ok(None);
            }
            stages.terrain.set(pos, id_of(names, "base:farmland")?);
            if !creative {
                stages.player = player_stage(views, player, vec![Op::WearHeld { amount: 1 }])?;
            }
        }
        BaseUse::PlantCrop { crop, seed } => {
            if views.terrain.block(above) != Some(AIR) {
                return Ok(None);
            }
            stages.player = player_stage(views, player, take_one(seed))?;
            stages
                .terrain
                .set(above, id_of(names, &format!("base:crop_{crop}_s1"))?);
        }
        BaseUse::PlantCane => {
            if views.terrain.block(above) != Some(AIR) || !check_side_water(views, names, pos) {
                return Ok(None);
            }
            stages.player = player_stage(views, player, take_one("seed_cane"))?;
            stages
                .terrain
                .set(above, id_of(names, "base:crop_cane_s1")?);
        }
        BaseUse::PlantBamboo => {
            if views.terrain.block(above) != Some(AIR) {
                return Ok(None);
            }
            stages.player = player_stage(views, player, take_one("seed_bamboo"))?;
            stages
                .terrain
                .set(above, id_of(names, "base:crop_bamboo_s1")?);
        }
        BaseUse::PlantKelp => {
            let above_name = views
                .terrain
                .block(above)
                .and_then(|b| names.get(b.0 as usize))
                .map(String::as_str);
            if !above_name.is_some_and(is_water_name) {
                return Ok(None);
            }
            stages.player = player_stage(views, player, take_one("kelp"))?;
            stages.terrain.set(above, id_of(names, "base:flora_kelp")?);
        }
        BaseUse::PlantSapling { block, item } => {
            if views.terrain.block(above) != Some(AIR) {
                return Ok(None);
            }
            stages.player = player_stage(views, player, take_one(item))?;
            stages.terrain.set(above, id_of(names, block)?);
        }
        BaseUse::HangGlowBerry => {
            if views.terrain.block(below) != Some(AIR) {
                return Ok(None);
            }
            stages.player = player_stage(views, player, take_one("glow_berry"))?;
            stages
                .terrain
                .set(below, id_of(names, "base:glow_berry_vine")?);
        }
        BaseUse::PlaceTrunkFungus => {
            if views.terrain.block(above) != Some(AIR) {
                return Ok(None);
            }
            stages.player = player_stage(views, player, take_one("trunk_fungus"))?;
            stages
                .terrain
                .set(above, id_of(names, "base:trunk_fungus")?);
        }
        BaseUse::PickBerry => {
            stages
                .terrain
                .set(pos, id_of(names, "base:wild_berry_bush_picked")?);
            stages.player = player_stage(
                views,
                player,
                vec![Op::Give {
                    key: ResKey::plain("berry".to_owned()),
                    count: 2,
                }],
            )?;
        }
        BaseUse::PickGlowBerry => {
            stages
                .terrain
                .set(pos, id_of(names, "base:glow_berry_vine")?);
            stages.player = player_stage(
                views,
                player,
                vec![Op::Give {
                    key: ResKey::plain("glow_berry".to_owned()),
                    count: 1,
                }],
            )?;
        }
        BaseUse::HarvestCrop {
            produce,
            seed,
            crop,
        } => {
            stages
                .terrain
                .set(pos, id_of(names, &format!("base:crop_{crop}_s1"))?);
            stages.player = player_stage(
                views,
                player,
                vec![
                    Op::Give {
                        key: ResKey::plain(produce.to_owned()),
                        count: 2,
                    },
                    Op::Give {
                        key: ResKey::plain(seed.to_owned()),
                        count: 1,
                    },
                ],
            )?;
        }
        BaseUse::BoneMeal => {
            let blocks: Arc<PhysicsBlocks> = st.physics_blocks()?;
            let seed = st.dim.wildlife.seed();
            let (_, snap) = st
                .dim
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .context("missing terrain snapshot")?;
            let view = Cells {
                terrain: snap,
                blocks: &blocks,
            };
            let Some(edits) = apply_bone_meal(&view, pos, seed, now) else {
                return Ok(None);
            };
            stages.player = player_stage(views, player, take_one("bone_meal"))?;
            for (p, id) in edits {
                stages.terrain.set(p, id);
            }
        }
        BaseUse::CompostAdd { item } => {
            stages.player = player_stage(views, player, take_one(&item))?;
            st.dim.wildlife.set_pending_compost(PendingCompost::Add {
                pos,
                item,
                salt: now,
            });
        }
        BaseUse::CompostHarvest => {
            stages.player = player_stage(
                views,
                player,
                vec![Op::Give {
                    key: ResKey::plain("bone_meal".to_owned()),
                    count: 1,
                }],
            )?;
            st.dim
                .wildlife
                .set_pending_compost(PendingCompost::Harvest { pos });
        }
    }
    Ok(Some(stages))
}
