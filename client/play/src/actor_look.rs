//! What actors look like: the play layer picks a tile and light, the renderer draws.
//!
//! Passive actors are plain box models (see `mw_scene::voxel::actor_mesh`) painted
//! with one block's tile; hostile mobs are blocky humanoids (`actor_humanoid`); no GPU type reaches the game logic.

use crate::game::VoxelGame;
use mw_scene::voxel::actor_humanoid::ActorSkin;
use mw_scene::voxel::actor_mesh::ActorDraw;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::arrow_mesh::ARROW_KIND;
use mw_scene::voxel::creature::CreatureSkin;
use mw_world::{BlockPos, Coord};
use std::collections::HashMap;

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
        let blocks = self
            .block_tiles
            .get_or_init(|| self.tile_blocks().into_iter().collect());
        let default_tile = blocks.get(ACTOR_BLOCK).map_or(0, |t| t[0]);
        let eye = blocks.get(ACTOR_EYE_BLOCK).map(|t| t[0]);
        let world = self.dim.streamer.world();
        // 一群里同种的很多，贴图和造型每种只查一次。
        let mut looks: HashMap<&str, Look> = HashMap::new();
        let falling = self.falling_actors();
        let standing = actors.iter().map(|a| (a, self.strike_tip(a.id)));
        standing
            .chain(falling.iter().map(|(a, tip)| (a, *tip)))
            .map(|(a, tip)| {
                let look = looks.entry(&a.kind_name).or_insert_with(|| {
                    let tile = self
                        .dim
                        .actors
                        .tile_block(&a.kind_name)
                        .and_then(|name| blocks.get(name))
                        .map_or(default_tile, |t| t[0]);
                    Look {
                        tile,
                        skin: self.actor_skin(&a.kind_name),
                        creature: self.creature_skin(&a.kind_name),
                        arrow: (a.kind_name == ARROW_KIND).then(|| {
                            // 和手里那支箭同一套贴图；包里没有时用方块贴图顶上。
                            std::array::from_fn(|i| match self.icon_slot(ARROW_TILES[i]) {
                                0 => blocks.get(ARROW_BLOCKS[i]).map_or(default_tile, |t| t[0]),
                                slot => slot,
                            })
                        }),
                    }
                });
                let at = BlockPos::new(
                    a.pos[0].floor() as Coord,
                    (a.pos[1] + f64::from(a.height) * 0.5).floor() as Coord,
                    a.pos[2].floor() as Coord,
                );
                let light = world.light_or_sky(at, self.registry());
                ActorDraw {
                    actor: a.clone(),
                    skin: look.skin,
                    anim: Default::default(),
                    creature: look.creature.as_ref().map(|skin| CreatureSkin {
                        down: self.actor_is_down(a.id),
                        ..skin.clone()
                    }),
                    arrow: look.arrow,
                    tip,
                    tile: look.tile,
                    eye_tile: eye.unwrap_or(look.tile),
                    block_light: light.block * 17,
                    sky_light: light.sky * 17,
                    hurt: self.actor_hurt(a.id),
                }
            })
            .collect()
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
