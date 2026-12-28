//! What actors look like: the play layer picks a tile and light, the renderer draws.
//!
//! Passive actors are plain box models (see `mw_scene::voxel::actor_mesh`) painted
//! with one block's tile; hostile mobs are blocky humanoids (`actor_humanoid`); no GPU type reaches the game logic.

mod pose;
mod warden;

use crate::game::VoxelGame;
use mw_scene::voxel::actor_anim::ActorAnim;
use mw_scene::voxel::actor_humanoid::ActorSkin;
use mw_scene::voxel::actor_mesh::ActorDraw;
use mw_scene::voxel::actor_tip::Tip;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::arrow_mesh::ARROW_KIND;
use mw_scene::voxel::creature::CreatureSkin;
use mw_world::{BlockPos, Coord};
use std::collections::HashMap;
use std::time::Instant;

/// Block whose first face paints actors when the pack has it.
const ACTOR_BLOCK: &str = "base:clay";
/// 箭杆、箭镞、尾羽用的方块贴图。
const ARROW_BLOCKS: [&str; 3] = ["base:planks", "base:cobble", "base:cloth_white"];
const ARROW_TILES: [&str; 3] = [
    "base:held_wood",
    "base:held_head_flint",
    "base:held_feather",
];
/// 眼睛用的方块贴图：亮色晶体，在任何身体颜色上都醒目。
const ACTOR_EYE_BLOCK: &str = "base:vault_crystal_block";

struct StrHasher(u64);
impl std::hash::Hasher for StrHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut h = self.0;
        for &b in bytes {
            h = h.wrapping_mul(0x100_0000_01b3) ^ u64::from(b);
        }
        self.0 = h;
    }
}
#[derive(Default)]
struct BuildStrHasher;
impl std::hash::BuildHasher for BuildStrHasher {
    type Hasher = StrHasher;
    fn build_hasher(&self) -> StrHasher {
        StrHasher(0xcbf2_9ce4_8422_2325)
    }
}

/// 一种生物共用的贴图和造型。
struct Look {
    tile: u16,
    skin: Option<ActorSkin>,
    creature: Option<CreatureSkin>,
    arrow: Option<[u16; 3]>,
}

impl VoxelGame {
    /// Interpolated actors (`FrameOutput::actors`) as drawable instances with
    /// the resident tile and the light at their position.
    pub fn actor_draws(&self, actors: &[ActorRenderInstance]) -> Vec<ActorDraw> {
        self.build_actor_draws(actors.iter().map(|a| (a, ActorAnim::default())))
    }

    /// 仅构建 `kept` 指定下标的生物绘制数据，并直接填入对应动作，避免预先复制生物列表。
    pub fn actor_draws_selected(
        &self,
        actors: &[ActorRenderInstance],
        kept: &[usize],
        anims: &[ActorAnim],
    ) -> Vec<ActorDraw> {
        self.build_actor_draws(kept.iter().map(|&i| (&actors[i], anims[i])))
    }

    fn build_actor_draws<'a>(
        &self,
        items: impl Iterator<Item = (&'a ActorRenderInstance, ActorAnim)>,
    ) -> Vec<ActorDraw> {
        let blocks = self
            .block_tiles
            .get_or_init(|| self.tile_blocks().into_iter().collect());
        let default_tile = blocks.get(ACTOR_BLOCK).map_or(0, |t| t[0]);
        let eye = blocks.get(ACTOR_EYE_BLOCK).map(|t| t[0]);
        let world = self.dim.streamer.world();
        let reg = self.registry();
        let now = Instant::now();
        let has_strikes = self.has_strikes();
        let has_down = self.has_remote_down() || !self.dim.simulation.state().packs.is_empty();
        // 一群里同种的很多，贴图和造型每种只查一次；用轻量散列比 SipHash 和线性查表都快。
        let mut looks: HashMap<&'a str, Look, BuildStrHasher> = HashMap::default();
        let mut last_light: Option<(BlockPos, mw_world::Light)> = None;
        let sample_light = |last: &mut Option<(BlockPos, mw_world::Light)>, at: BlockPos| {
            if let Some((pos, light)) = *last {
                if pos == at {
                    return light;
                }
            }
            let light = world.light_or_sky(at, reg);
            *last = Some((at, light));
            light
        };
        let falling = self.falling_actors();
        let has_hurt = self.dim.actors.motions.has_hurt() || !falling.is_empty();
        let mut out = Vec::with_capacity(items.size_hint().0 + falling.len());
        let mut build_draw = |a: &ActorRenderInstance, anim: ActorAnim, tip: Tip, look: &Look| {
            let at = BlockPos::new(
                a.pos[0].floor() as Coord,
                (a.pos[1] + f64::from(a.height) * 0.5).floor() as Coord,
                a.pos[2].floor() as Coord,
            );
            let light = sample_light(&mut last_light, at);
            let hurt = if has_hurt {
                self.dim.actors.motions.hurt_at(a.id, now)
            } else {
                0.0
            };
            let down = has_down && self.actor_is_down(a.id);
            ActorDraw {
                actor: a.clone(),
                skin: look.skin,
                anim,
                creature: look.creature.as_ref().map(|skin| CreatureSkin {
                    down,
                    ..skin.clone()
                }),
                arrow: look.arrow,
                tip,
                tile: look.tile,
                eye_tile: eye.unwrap_or(look.tile),
                block_light: light.block * 17,
                sky_light: light.sky * 17,
                hurt,
            }
        };
        for (a, anim) in items {
            let tip = if has_strikes {
                self.strike_tip(a.id)
            } else {
                Tip::default()
            };
            let look = looks
                .entry(a.kind_name.as_str())
                .or_insert_with(|| self.build_look(blocks, default_tile, &a.kind_name));
            out.push(build_draw(a, anim, tip, look));
        }
        for (a, tip) in &falling {
            let fallback;
            let look = match looks.get(a.kind_name.as_str()) {
                Some(found) => found,
                None => {
                    fallback = self.build_look(blocks, default_tile, &a.kind_name);
                    &fallback
                }
            };
            out.push(build_draw(a, ActorAnim::default(), *tip, look));
        }
        out
    }

    fn build_look(
        &self,
        blocks: &HashMap<String, [u16; 6]>,
        default_tile: u16,
        kind: &str,
    ) -> Look {
        let tile = self
            .dim
            .actors
            .tile_block(kind)
            .and_then(|name| blocks.get(name))
            .map_or(default_tile, |t| t[0]);
        Look {
            tile,
            skin: self.actor_skin(kind),
            creature: self.creature_skin(kind),
            arrow: (kind == ARROW_KIND).then(|| {
                // 和手里那支箭同一套贴图；包里没有时用方块贴图顶上。
                std::array::from_fn(|i| match self.icon_slot(ARROW_TILES[i]) {
                    0 => blocks.get(ARROW_BLOCKS[i]).map_or(default_tile, |t| t[0]),
                    slot => slot,
                })
            }),
        }
    }

    /// 有专门造型的种类，站着的样子；内容包缺贴图时退回盒子。
    fn creature_skin(&self, kind: &str) -> Option<CreatureSkin> {
        let species = self.models.creatures.species_of(kind)?;
        let model = self.models.creatures.get(species);
        let names = model.as_ref().and_then(|m| m.tiles.clone());
        let mut tiles = [0; 6];
        for (slot, name) in tiles
            .iter_mut()
            .zip(names.unwrap_or_else(|| species.tile_names()))
        {
            *slot = self.models.icon_id(&name).map(|id| self.slots.slot(id))?;
        }
        Some(CreatureSkin {
            species,
            tiles,
            down: false,
            model,
        })
    }

    /// Humanoid skin of a hostile kind, from the pack's `mob_*` textures;
    /// `None` (plain box) for other kinds or a pack that lacks them.
    fn actor_skin(&self, kind: &str) -> Option<ActorSkin> {
        let slot = |name: &str| {
            self.models
                .icon_id(&format!("base:mob_{name}"))
                .map(|id| self.slots.slot(id))
        };
        match kind {
            crate::village::VILLAGER_KIND => {
                let side = slot("villager_head")?;
                let hat = [slot("villager_hat_front")?, slot("villager_hat_top")?];
                let torso_side = slot("villager_torso_side")?;
                Some(ActorSkin {
                    head: [side, side, side, side, slot("villager_face")?, side],
                    cap: Some([hat[0], hat[0], hat[1]]),
                    torso: [
                        torso_side,
                        torso_side,
                        torso_side,
                        torso_side,
                        slot("villager_torso_front")?,
                        torso_side,
                    ],
                    arm: slot("villager_arm")?,
                    leg: slot("villager_leg")?,
                    arm_pitch: [0.0, 0.0],
                })
            }
            "base:mob_wanderer" => {
                let (side, back) = (slot("walker_head_side")?, slot("walker_head_back")?);
                let torso_side = slot("walker_torso_side")?;
                Some(ActorSkin {
                    head: [
                        side,
                        side,
                        slot("walker_head_bottom")?,
                        slot("walker_head_bottom")?,
                        slot("walker_face")?,
                        back,
                    ],
                    cap: Some([slot("cap_front")?, slot("cap_side")?, slot("cap_top")?]),
                    torso: [
                        torso_side,
                        torso_side,
                        torso_side,
                        torso_side,
                        slot("walker_torso_front")?,
                        slot("walker_torso_back")?,
                    ],
                    arm: slot("walker_arm")?,
                    leg: slot("walker_leg")?,
                    arm_pitch: [-1.35, -1.45],
                })
            }
            "base:mob_wanderer_ranged" => {
                let side = slot("archer_head_side")?;
                let torso_side = slot("archer_torso_side")?;
                Some(ActorSkin {
                    head: [side, side, side, side, slot("archer_face")?, side],
                    cap: None,
                    torso: [
                        torso_side,
                        torso_side,
                        torso_side,
                        torso_side,
                        slot("archer_torso_front")?,
                        torso_side,
                    ],
                    arm: slot("archer_arm")?,
                    leg: slot("archer_leg")?,
                    arm_pitch: [-1.2, -0.3],
                })
            }
            _ => None,
        }
    }
}
