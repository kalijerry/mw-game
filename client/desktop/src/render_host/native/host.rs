//! 把游戏的窗口、场景和可选能力接到本机设备。
use super::*;

impl RenderHost for Native {
    fn backend_name(&self) -> &'static str {
        "native"
    }
    fn shader_packs(
        &mut self,
        intent: Option<mw_ui::shader_packs::PackIntent>,
    ) -> Option<mw_ui::shader_packs::EditorUpdate> {
        self.packs(intent)
    }
    fn backend_override(&self) -> bool {
        self.overridden
    }
    fn resize(&mut self, size: [u32; 2]) {
        if self.size != size {
            self.problem = self.change_size(size).err();
        }
    }
    fn suspend_window(&mut self) {
        self.resize([0, 0]);
    }
    fn resume_window(&mut self, window: Arc<Window>, size: [u32; 2]) -> Result<(), String> {
        if handle(self.window.as_deref())? != handle(Some(&window))? || self.problem.is_some() {
            return self.rebuild(Some(window), size);
        }
        self.window = Some(window);
        self.change_size(size)
    }
    fn time_of_day(&self) -> f32 {
        self.day
    }
    fn set_time_of_day(&mut self, time: f32) {
        self.day = time.rem_euclid(1.);
    }
    fn fit_fog(&mut self, radius: i32) {
        let far = radius.max(1) as f32 * 16.;
        self.set_fog_range(far * 0.55, far * 0.9);
    }
    fn set_fog_range(&mut self, near: f32, far: f32) {
        self.fog = [near, far.max(near + 0.01)];
    }
    fn voxels_ready(&self) -> bool {
        self.tiles.is_some()
    }
    fn apply_egui_textures(&mut self, delta: egui::TexturesDelta) {
        self.canvas.update(delta);
    }
    fn flush(&mut self) {
        if let Err(e) = self.background() {
            self.problem = Some(e);
        }
    }
    fn draw(
        &mut self,
        frame: &Frame<'_>,
        ctx: &egui::Context,
        full: egui::FullOutput,
        screenshot: Option<&Path>,
    ) -> Result<(), String> {
        self.paint(
            frame,
            None,
            WindowDraw {
                ctx,
                full,
                shot: screenshot,
                targets: None,
            },
        )
    }
    fn submit_picture(
        &mut self,
        picture: &Picture<'_>,
        window: WindowDraw<'_>,
    ) -> Result<(), String> {
        self.day = picture.moment.day_fraction;
        self.paint(picture.scene, Some(picture.moment), window)
    }
    fn take_shots(&mut self) -> Vec<(PathBuf, Result<(), String>)> {
        if let Err(e) = self.poll() {
            self.shots.cancel(&e);
        }
        self.shots.take()
    }
    fn gpu_info(&self) -> GpuInfo {
        self.info.clone()
    }
    fn gpu_ms(&self) -> Option<f32> {
        (self.reply.gpu_ms >= 0.).then_some(self.reply.gpu_ms)
    }
    fn gpu_passes(&self) -> Vec<HostPassTime> {
        metrics::passes(&self.reply)
    }
    fn draw_times(&self) -> HostDrawTimes {
        self.times
    }
    fn voxel_stats(&self) -> Option<HostVoxelStats> {
        None
    }
    fn set_vsync(&mut self, on: bool) -> String {
        let flags = (self.flags & !1) | u32::from(on);
        if self.flags != flags {
            self.flags = flags;
            self.problem = self.change_size(self.size).err();
        }
        match self.reply.mode {
            0 => "Immediate",
            1 => "Mailbox",
            _ => "Fifo",
        }
        .into()
    }
    fn render_size(&self) -> ([u32; 2], Option<&str>) {
        (self.eye_size(), self.problem.as_deref())
    }
    fn window_pixels(&self) -> u64 {
        u64::from(self.size[0]) * u64::from(self.size[1])
    }
    fn map_pointer(&self, raw: &mut egui::RawInput) {
        self.layout.input(raw);
    }
    fn streams_parts(&self) -> bool {
        true
    }
    fn capabilities(&self) -> HostCapabilities {
        HostCapabilities {
            weather: true,
            cracks: true,
            first_person_hand: true,
            attached_spaces: true,
            shadows: true,
            ..HostCapabilities::baseline()
        }
    }
    fn clear_world_residuals(&mut self) {
        self.canvas.hand.clear();
        self.canvas.lamp = 0.;
        self.immersed = 0.;
        self.water = None;
        self.draws.dynamic.clear();
        self.draws.forget_parts(&mut self.world.geometry);
    }
    fn update_hand(
        &mut self,
        hand: &mut crate::hand::Hand,
        game: &mw_play::VoxelGame,
        view: crate::hand::View<'_>,
    ) {
        let sky = mw_scene::voxel::sky::DayCycle::new(self.day).state();
        self.canvas
            .update_hand(hand, game, view, sky.sun_dir.into(), sky.daylight);
    }
    fn set_submerged(&mut self, state: crate::voxel_view::Immersion) {
        self.water = state.water.filter(|_| !state.in_lava);
        self.immersed = if state.in_lava {
            1.
        } else if state.water.is_some() {
            0.78
        } else {
            0.
        };
    }
    fn draw_moving(
        &mut self,
        moving: &mut crate::moving::Moving,
        game: &mut mw_play::VoxelGame,
        actors: &[mw_scene::voxel::actors::ActorRenderInstance],
        frame: &Frame<'_>,
    ) {
        self.moving(moving, game, actors, frame);
    }
    fn draw_cracks(
        &mut self,
        game: &mw_play::VoxelGame,
        out: &mw_play::FrameOutput,
        command: bool,
        remote: &[mw_net::DigMark],
    ) {
        self.draws.marks.clear();
        if command {
            return;
        }
        self.draws.marks = crate::voxel_view::space_marks(game);
        let Some(base) = self
            .tiles
            .as_ref()
            .and_then(|t| cracks::slot(t.1.layers.len()))
        else {
            return;
        };
        let layers = crate::voxel_view::build_cracks(out, game, remote);
        self.draws.dynamic.extend(
            layers
                .into_iter()
                .filter_map(|layer| cracks::mesh(base, layer)),
        );
    }
}
