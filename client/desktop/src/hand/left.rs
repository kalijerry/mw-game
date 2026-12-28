//! 左手：只拿副手格里的东西，空着时整只手不画。
//!
//! 摆法是右手的镜像。副手不挥击、不拉弓；从副手放下东西时左手往前递一下。

use super::{arm_turn, assets::Thing, mesh};
use glam::{Mat4, Vec3};
use mw_graphics::viewmodel::HandVertex;
use mw_items::ItemStack;
use mw_scene::voxel::held::{self, HandMotion};

pub(super) struct Left {
    motion: HandMotion,
    /// 正在显示的东西：键和它的网格、贴图。
    pub thing: Option<(u64, Option<Thing>)>,
    sway: held::Sway,
    /// 上一帧副手那一叠的键和数量，数量变少就是用掉了。
    stack: (u64, u32),
}

impl Default for Left {
    fn default() -> Self {
        Self {
            motion: HandMotion::left(),
            thing: None,
            sway: Default::default(),
            stack: (0, 0),
        }
    }
}

impl Left {
    /// 步进一帧。`main` 是右手这一帧的输入，走路、转头两只手一起。
    pub fn step(&mut self, stack: Option<ItemStack>, main: held::Input) -> held::Pose {
        let key = super::key_of(stack);
        let count = stack.map_or(0, |s| u32::from(s.count));
        let used = key != 0 && self.stack.0 == key && count < self.stack.1;
        self.stack = (key, count);
        self.motion.step(&held::Input {
            key,
            attack: false,
            used,
            eating: false,
            draw: 0.,
            ..main
        })
    }

    /// 要显示的东西换了。
    pub fn put(&mut self, key: u64, thing: Option<Thing>) {
        self.thing = Some((key, thing));
        self.sway = Default::default();
    }

    /// 要重读的键：还没读过，或收起旧的之后该换新的了。
    pub fn wants(&self, pose: &held::Pose, key: u64) -> bool {
        pose.key == key && self.thing.as_ref().is_none_or(|(k, _)| *k != key)
    }

    pub fn images(&self) -> &[mw_graphics::voxel::compose::Image] {
        match &self.thing {
            Some((_, Some(t))) => &t.images,
            _ => &[],
        }
    }

    /// 拼左手和手里的东西。`first` 是这件东西的贴图起点，`arm` 是手臂贴图起点。
    pub fn draw(
        &mut self,
        out: &mut Vec<HandVertex>,
        pose: &held::Pose,
        (first, arm): (u32, u32),
        up: Vec3,
        dt: f32,
    ) {
        let Some((_, Some(thing))) = &self.thing else {
            return;
        };
        let place = pose.hand * mirrored(thing.local);
        mesh::push(out, &thing.quads, place, first);
        mesh::flames(out, thing, place, up, &mut self.sway, dt);
        mesh::push(
            out,
            &held::arm(),
            pose.hand * mirrored(arm_turn(false)),
            arm,
        );
    }
}

/// 左右对调的摆放。两边各翻一次，行列式不变，面的朝向不会反。
fn mirrored(m: Mat4) -> Mat4 {
    let flip = Mat4::from_scale(Vec3::new(-1., 1., 1.));
    flip * m * flip
}
