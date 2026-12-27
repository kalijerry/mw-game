//! 第一人称的手：认出手里是什么，按动作摆好，连同所在处的光交给渲染器。
//!
//! 模型和动作在 `mw_scene::voxel::held`（不碰材质包和显卡），贴图和形状在 [`assets`]，
//! 画法在 `mw_graphics::viewmodel`。这里只做接线。
pub(crate) mod assets;
mod fixtures;
mod floodlight;
pub(crate) mod shelf;

#[cfg(test)]
use assets::Assets;
use assets::Thing;
use glam::{DVec3, Mat3, Mat4, Vec3};
use mw_graphics::viewmodel::{HandFrame, HandLight, HandVertex, FLAME_IMAGE};
use mw_graphics::Renderer;
use mw_items::{ItemRegistry, ItemStack};
use mw_play::VoxelGame;
use mw_scene::voxel::held::{self, HandMotion, Quad};
use shelf::Shelf;

/// 手臂在手里的朝向：从握点向右下方伸回身边。
fn arm_turn(empty: bool) -> Mat4 {
    let turned = Mat4::from_rotation_y(std::f32::consts::PI + 0.55) * Mat4::from_rotation_x(-0.62);
    // 空手时整只手往画面里抬一点。
    let lift = if empty {
        Vec3::new(-0.05, 0.06, -0.02)
    } else {
        Vec3::ZERO
    };
    Mat4::from_translation(lift) * turned
}

/// 这一帧的情况。
pub struct View<'a> {
    pub held: Option<ItemStack>,
    pub items: &'a ItemRegistry,
    pub eye: DVec3,
    pub forward: Vec3,
    pub up: Vec3,
    /// 探照灯跟随玩家的真实眼位和视线，独立于第三人称和指挥台镜头。死亡时熄灭。
    pub aim: Option<(DVec3, Vec3)>,
    /// 第三人称、指挥台、死亡、隐藏界面时不画手。普通手持点光沿用原有规则。
    pub shown: bool,
    pub input: held::Input,
}

#[derive(Default)]
pub struct Hand {
    motion: HandMotion,
    lights: Vec<mw_graphics::voxel::lighting::LocalLight>,
    /// 后台读的材质包；没读完或读不出来时不画手。
    assets: Option<Shelf>,
    /// 正在显示的东西：键和它的网格、贴图。
    thing: Option<(u64, Option<Thing>)>,
    /// 手里是弓弩时：物品键和网格现在对应的拉弓进度。
    launcher: Option<(String, f32)>,
    images: Vec<mw_graphics::voxel::compose::Image>,
    vertices: Vec<HandVertex>,
    sun: f32,
    sway: held::Sway,
}

/// 物品对应的键，空手是 0。
pub fn key_of(held: Option<ItemStack>) -> u64 {
    held.map_or(0, |s| u64::from(s.item.0) + 1)
}

/// 跨后端复用的单帧手部绘制结果。
pub(crate) struct HandStep<'a> {
    pub vertices: &'a [HandVertex],
    pub key: u64,
    pub images: &'a [mw_graphics::voxel::compose::Image],
    pub view_to_world: Mat3,
    pub light: HandLight,
}

impl Hand {
    /// 用加载页上已经开始读的那一份。
    pub(crate) fn with_shelf(shelf: Shelf) -> Self {
        Self {
            assets: Some(shelf),
            ..Self::default()
        }
    }

    /// 材质包已读好的手，离屏截图用。
    pub(crate) fn loaded() -> Self {
        let shelf = Shelf::open();
        shelf.wait();
        Self::with_shelf(shelf)
    }

    /// 步进手部动画并拼装本帧网格与手持光源 `[x, y, z, emission]`（不碰具体图形后端）。
    pub(crate) fn step_hand(
        &mut self,
        game: &VoxelGame,
        view: View<'_>,
        sun_dir: Option<Vec3>,
    ) -> ([f64; 4], Option<HandStep<'_>>) {
        let key = key_of(view.held);
        let block = view.held.and_then(|s| game.bindings().block_of(s.item));
        let glow = block.map_or(0., |b| game.held_emission(b));
        let feet_eye = game.player().body.pos + DVec3::Y * f64::from(game.player().body.eye_height);
        let lamp = [feet_eye.x, feet_eye.y, feet_eye.z, f64::from(glow)];
        let pose = self.motion.step(&held::Input { key, ..view.input });
        if !view.shown {
            return (lamp, None);
        }
        if self.thing.as_ref().is_none_or(|(k, _)| *k != pose.key) && pose.key == key {
            self.load(game, &view, pose.key);
        }
        if pose.key == key {
            self.redraw(view.input.draw);
        }
        let Some((_, thing)) = &self.thing else {
            return (lamp, None);
        };
        let forward = view.forward.normalize_or(Vec3::NEG_Z);
        let right = forward.cross(view.up).normalize_or(Vec3::X);
        let up = right.cross(forward);
        let view_to_world = Mat3::from_cols(right, up, -forward);
        self.vertices.clear();
        let mut images = 0;
        // 弓弩另有一套摆法，手臂跟着握点但不跟器具转。
        let aimed = self
            .launcher
            .as_ref()
            .and_then(|(k, _)| held::gear_of(k))
            .and_then(|(kind, _)| self.motion.launcher(kind));
        let (grip, wrist) = aimed.unwrap_or((pose.hand, pose.hand));
        if let Some(t) = thing {
            let place = grip * t.local;
            push(&mut self.vertices, &t.quads, place, 0);
            images = t.images.len() as u32;
            push_flames(
                &mut self.vertices,
                t,
                place,
                view_to_world.transpose() * Vec3::Y,
                &mut self.sway,
                view.input.dt,
            );
        }
        let arm = wrist * arm_turn(thing.is_none());
        push(&mut self.vertices, &held::arm(), arm, images);

        // 月亮当主光时太阳在地下，朝反方向找遮挡。
        let sun = sun_dir.map_or(Vec3::Y, |d| if d.y < 0. { -d } else { d });
        let open = game.sun_reaches(view.eye, sun);
        self.sun += (open - self.sun) * (1. - (-10. * view.input.dt).exp());
        let [sky, block_light] = game.hand_light_at(view.eye);
        (
            lamp,
            Some(HandStep {
                vertices: &self.vertices,
                key: pose.key,
                images: &self.images,
                view_to_world,
                light: HandLight {
                    sky,
                    block: block_light.max(glow),
                    sun: self.sun,
                },
            }),
        )
    }

    pub fn update(&mut self, gpu: &mut Renderer, game: &VoxelGame, view: View<'_>) {
        let sun_dir = gpu.voxels().and_then(|(v, _)| {
            self.lights.clear();
            if v.layered() {
                self.lights.extend(view.floodlight());
                game.circuit_lamps(view.eye, |id, at, fixture, now| {
                    self.lights.push(fixtures::project(id, at, fixture, now));
                });
            }
            v.set_local_lights(&self.lights);
            v.sky_override.map(|s| Vec3::from(s.sun_dir))
        });
        let (lamp, step) = self.step_hand(game, view, sun_dir);
        if let Some((v, _)) = gpu.voxels() {
            v.hand_lamp = lamp;
        }
        gpu.set_hand(step.map(|s| HandFrame {
            vertices: s.vertices,
            key: s.key,
            images: s.images,
            view_to_world: s.view_to_world,
            light: s.light,
        }));
    }

    fn load(&mut self, game: &VoxelGame, view: &View<'_>, key: u64) {
        let shelf = self.assets.get_or_insert_with(Shelf::open);
        let Some(assets) = shelf.get() else { return };
        self.launcher = None;
        let thing = view.held.and_then(|stack| {
            let def = view.items.get(stack.item);
            let block = game.bindings().block_of(stack.item);
            let name = block
                .and_then(|b| mw_world::BlockRegistry::def(game.registry(), b))
                .map(|d| d.name.clone());
            if held::gear_of(&def.key).is_some_and(|(k, _)| k.draws()) {
                self.launcher = Some((def.key.clone(), view.input.draw));
            }
            name.and_then(|n| assets.block(&n))
                .or_else(|| assets.gear(&def.key, view.input.draw))
                .or_else(|| assets.item(&def.key, def.icon_name()))
        });
        self.images = thing.as_ref().map_or_else(Vec::new, |t| t.images.clone());
        self.images.extend(assets.arm());
        self.thing = Some((key, thing));
        self.sway = Default::default();
    }

    /// 拉弓进度变了就重拼弓弩的网格；贴图不变。
    fn redraw(&mut self, draw: f32) {
        let Some((key, at)) = &mut self.launcher else {
            return;
        };
        if (*at - draw).abs() < 0.01 && (draw > 0. || *at == 0.) && (draw < 1. || *at >= 1.) {
            return;
        }
        *at = draw;
        let Some((kind, _)) = held::gear_of(key) else {
            return;
        };
        if let Some((_, Some(thing))) = &mut self.thing {
            thing.quads = held::gear(kind, draw).quads;
        }
    }
}

/// 手里东西上的火苗。`up` 是世界的上方在视图里的方向。
fn push_flames(
    out: &mut Vec<HandVertex>,
    thing: &Thing,
    place: Mat4,
    up: Vec3,
    sway: &mut held::Sway,
    dt: f32,
) {
    let Some((first, _)) = thing.flames.first() else {
        return;
    };
    let bend = sway.step(place.transform_point3(Vec3::from(first.foot)), up, dt);
    for (order, (flame, tone)) in thing.flames.iter().enumerate() {
        for q in flame.cards(place, up, bend, order) {
            for k in [0, 1, 2, 0, 2, 3] {
                out.push(HandVertex {
                    pos: q.pos[k],
                    normal: *tone,
                    uv: q.uv[k],
                    image: FLAME_IMAGE,
                });
            }
        }
    }
}

/// 把手坐标系的面摆到视图空间，贴图编号加上 `first`。
fn push(out: &mut Vec<HandVertex>, quads: &[Quad], place: Mat4, first: u32) {
    let turn = Mat3::from_mat4(place);
    for q in quads {
        let normal = (turn * Vec3::from(q.normal)).normalize_or_zero().to_array();
        for k in [0, 1, 2, 0, 2, 3] {
            out.push(HandVertex {
                pos: place.transform_point3(Vec3::from(q.pos[k])).to_array(),
                normal,
                uv: q.uv[k],
                image: u32::from(q.image) + first,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_block_of_the_pack_can_be_held() {
        let assets = Assets::load().unwrap();
        let names: Vec<String> = assets.block_names();
        let missing: Vec<&String> = names.iter().filter(|n| assets.block(n).is_none()).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn the_arm_has_one_image_per_part() {
        assert_eq!(Assets::load().unwrap().arm().len(), held::ARM_IMAGES.len());
    }
}
