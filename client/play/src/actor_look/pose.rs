//! 零克隆的合批生物姿态准备：先缓存种类外观，再借用 `PoseInput` 直接交给 [`Herd::pose_inputs`]。

use super::{BuildStrHasher, Look, ACTOR_BLOCK, ACTOR_EYE_BLOCK};
use crate::game::VoxelGame;
use mw_scene::voxel::actor_anim::ActorAnim;
use mw_scene::voxel::actor_mesh::ActorDraw;
use mw_scene::voxel::actor_tip::Tip;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::creature::herd::{CreatureFrame, Herd, MirrorReach, PoseInput};
use mw_scene::voxel::creature::CreatureSkin;
use mw_village::PACK_BEAST_KIND;
use mw_world::{BlockPos, Coord, Light};
use std::collections::HashMap;
use std::time::Instant;

const OPEN_SKY: Light = Light { block: 0, sky: 15 };

fn sample_light(
    world: &mw_world::World,
    reg: &dyn mw_world::BlockRegistry,
    last: &mut Option<(BlockPos, Light)>,
    a: &ActorRenderInstance,
) -> Light {
    let at = BlockPos::new(
        a.pos[0].floor() as Coord,
        (a.pos[1] + f64::from(a.height) * 0.5).floor() as Coord,
        a.pos[2].floor() as Coord,
    );
    if let Some((pos, light)) = *last {
        if pos == at {
            return light;
        }
    }
    let light = world.light_or_sky(at, reg);
    *last = Some((at, light));
    light
}

/// 蓄力的震荡者一闪一闪地发亮。
fn charge_glow(kind: &str, anim: &ActorAnim, block: u8) -> u8 {
    let lit = kind == "base:mob_shocker" && anim.coil > 0.2 && (anim.clock * 18.0).sin() > 0.0;
    if lit {
        255
    } else {
        block
    }
}

impl VoxelGame {
    /// 面向合批生物渲染的零克隆入口：能合批的只构造借用 [`PoseInput`] 交给 `herd`，
    /// 仅对非生物、未合批及下落中的个体构造 owned [`ActorDraw`] 返回。
    #[allow(clippy::too_many_arguments)]
    pub fn pose_actors(
        &self,
        actors: &[ActorRenderInstance],
        kept: &[usize],
        anims: &[ActorAnim],
        herd: &mut Herd,
        mirror: Option<MirrorReach>,
        detail_eyes: &[[f64; 3]],
        revision: u64,
        out: &mut CreatureFrame,
    ) -> Vec<ActorDraw> {
        let blocks = self
            .block_tiles
            .get_or_init(|| self.tile_blocks().into_iter().collect());
        let default_tile = blocks.get(ACTOR_BLOCK).map_or(0, |t| t[0]);
        let eye = blocks.get(ACTOR_EYE_BLOCK).map(|t| t[0]);
        let world = self.dim.streamer.world();
        let empty_world = world.loaded_count() == 0;
        let reg = self.registry();
        let now = Instant::now();
        let has_strikes = self.has_strikes();
        let has_down = self.has_remote_down() || !self.dim.simulation.state().packs.is_empty();
        let falling = self.falling_actors();
        let has_hurt = self.dim.actors.motions.has_hurt() || !falling.is_empty();

        // 第一遍：先填满不可变的种类外观表，避免第二遍与借用输入产生生命周期冲突。
        let mut looks: HashMap<&str, Look, BuildStrHasher> = HashMap::default();
        for &i in kept {
            let kind = actors[i].kind_name.as_str();
            looks
                .entry(kind)
                .or_insert_with(|| self.build_look(blocks, default_tile, kind));
        }
        for (a, _) in &falling {
            let kind = a.kind_name.as_str();
            looks
                .entry(kind)
                .or_insert_with(|| self.build_look(blocks, default_tile, kind));
        }

        // 驮兽的毯子一色一套外观，在借出输入之前备好。
        let beast = looks.get(PACK_BEAST_KIND).and_then(|l| l.creature.as_ref());
        let blankets = beast.map(|skin| self.blanket_skins(skin));
        let total = kept.len() + falling.len();
        let mut inputs: Vec<PoseInput<'_>> = Vec::with_capacity(total);
        let mut input_looks: Vec<&Look> = Vec::with_capacity(total);
        let mut rest: Vec<ActorDraw> = Vec::new();
        let eye_tile = eye.unwrap_or(default_tile);
        let mut last_light = None;
        let mut last_look: Option<(&str, &Look)> = None;

        let items = kept
            .iter()
            .map(|&i| {
                let a = &actors[i];
                let tip = if has_strikes {
                    self.strike_tip(a.id)
                } else {
                    Tip::default()
                };
                (a, anims[i], tip)
            })
            .chain(
                falling
                    .iter()
                    .map(|(a, tip)| (a, ActorAnim::default(), *tip)),
            );
        for (a, anim, tip) in items {
            let light = if empty_world {
                OPEN_SKY
            } else {
                sample_light(world, reg, &mut last_light, a)
            };
            let hurt = if has_hurt {
                self.dim.actors.motions.hurt_at(a.id, now)
            } else {
                0.0
            };
            let down = has_down && self.actor_is_down(a.id);
            let kind = a.kind_name.as_str();
            let look = match last_look {
                Some((prev, cached)) if prev == kind => cached,
                _ => {
                    let cached = &looks[kind];
                    last_look = Some((kind, cached));
                    cached
                }
            };
            if let Some(mut skin) = look.creature.as_ref() {
                if let (PACK_BEAST_KIND, Some(all)) = (kind, &blankets) {
                    skin = &all[self.blanket_of(a.id)];
                }
                inputs.push(PoseInput {
                    actor: a,
                    skin,
                    down,
                    tip,
                    anim,
                    block_light: charge_glow(kind, &anim, light.block * 17),
                    sky_light: light.sky * 17,
                    hurt,
                });
                input_looks.push(look);
            } else {
                rest.push(ActorDraw {
                    actor: a.clone(),
                    skin: look.skin,
                    anim,
                    creature: None,
                    arrow: look.arrow,
                    tip,
                    tile: look.tile,
                    eye_tile: eye.unwrap_or(look.tile),
                    block_light: light.block * 17,
                    sky_light: light.sky * 17,
                    hurt,
                });
            }
        }

        let unbatched = herd.pose_inputs(&inputs, mirror, detail_eyes, revision, out);
        rest.reserve(unbatched.len());
        for idx in unbatched {
            let inp = &inputs[idx];
            let look = input_looks[idx];
            rest.push(ActorDraw {
                actor: inp.actor.clone(),
                skin: look.skin,
                anim: inp.anim,
                creature: Some(CreatureSkin {
                    down: inp.down,
                    ..inp.skin.clone()
                }),
                arrow: look.arrow,
                tip: inp.tip,
                tile: look.tile,
                eye_tile: if eye.is_some() { eye_tile } else { look.tile },
                block_light: inp.block_light,
                sky_light: inp.sky_light,
                hurt: inp.hurt,
            });
        }
        rest
    }
}
