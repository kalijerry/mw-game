//! 换世界时沿用渲染器：贴图和管线原样留下，属于上一个世界的东西全部换成新的。
//! 和 [`VoxelRenderer::new`] 逐项对应，加字段时两边都要想一下。

use super::arena::Arena;
use super::chunk_table::ChunkTable;
use super::dynamic::DynamicRing;
use super::indirect::IndirectBuffers;
use super::*;

impl VoxelRenderer {
    /// 回到刚建好时的样子。裂纹和漏风高亮的贴图是随包的，不动；
    /// 倒影模型的缓冲绑在材质组里，也留着，下一帧整个重写。
    pub(crate) fn forget_world(&mut self, device: &Device) {
        let indices = quads::index_buffer(device);
        let mdi = self.indirect.is_some();
        self.chunks = ChunkTable::default();
        if let Some(maps) = self.shadow.as_mut().and_then(|s| s.lamps.as_mut()) {
            maps.forget();
        }
        self.spaces = spaces::Spaces::new(device, self.spaces.rest.clone());
        self.arena = Arena::new("opaque vertex page", indices.clone());
        self.translucent_arena = Arena::new("translucent vertex page", indices);
        self.casters = shadow_layer::ShadowLayer::pair(device, mdi);
        self.dynamic = DynamicRing::new(device);
        self.unseen = DynamicRing::new(device);
        self.parts = parts::Parts::new(device);
        self.creatures = creatures::Creatures::new(device);
        self.water.forget_world();
        self.warm_effects(device);
        self.selection = select::Selection::default();
        self.indirect = mdi.then(|| IndirectBuffers::new(device));
        self.last_stats = VoxelStats::default();
        self.prepare_times = Default::default();
        self.shadow_on = false;
        self.fog = [90., 150.];
        self.hand_lamp = [0.; 4];
        self.local_lights.clear();
        self.held_lights.clear();
        self.moving_lights.clear();
        self.spark_lights.clear();
        self.sky_override = None;
        self.cloud_clock = Default::default();
        self.forget_cloud_history();
        self.rain = rain::Rain::default();
        self.material_state.reset();
        self.energy = Default::default();
        self.plumes = Default::default();
        self.particles = Default::default();
        self.origin = Default::default();
        self.effects = effects::Effects::ALL;
    }
}
