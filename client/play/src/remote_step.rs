//! 远端帧仅运行输入、位置预测、方块预测与网格更新。不开本地模拟、拾取或玩法包回调。
use crate::{
    game::{FrameOutput, VoxelGame},
    survival::{Hand, Survival},
};
use mw_player::{FrameInput, UseAction};
use mw_world::{BlockPos, BlockRegistry as _};

impl VoxelGame {
    pub(crate) fn remote_step(
        &mut self,
        input: &FrameInput,
        dt: f32,
        mut survival: Option<&mut Survival<'_>>,
    ) -> (FrameOutput, bool) {
        let mut input = self.ride(self.gate_input(*input), dt);
        let mut notes = std::mem::take(&mut self.life.pending_notices);
        self.gun_input(&mut input, dt, &mut notes);
        input = self.remote_drive(input, dt, survival.as_deref_mut(), &mut notes);
        self.times.finish_part("vehicles");
        let mut hand = Hand::Main;
        let spectating = survival.as_deref().is_some_and(|s| s.mode == crate::survival::Mode::Spectator);
        let held = match survival.as_deref_mut() {
            Some(s) => {
                if let Some(slot) = input.slot_key.take() { self.player.hotbar.select(slot); }
                let scroll = std::mem::take(&mut input.scroll);
                if spectating { self.step_spectator_speed(-scroll); } else { self.player.hotbar.scroll(scroll); }
                s.inv.select(self.player.hotbar.selected());
                s.placing(&self.bindings).map(|(b, h)| { hand = h; b })
            }
            None => Some(self.hotbar.blocks[self.player.hotbar.selected()]),
        };
        #[cfg(feature = "factory")]
        let pouch = crate::frequency::use_pouch(&mut input, survival.as_deref());
        #[cfg(feature = "farm")]
        let basket = crate::basket::use_basket(&mut input, survival.as_deref());
        input.holds_block = held.is_some();
        input.hands_empty = survival.as_deref().is_some_and(|s| s.inv.hands_empty());
        input.block_passable = held.is_some_and(|b| !self.registry.is_solid(b));
        #[cfg(feature = "combat")]
        let shot = self.tick_bow(
            &mut input,
            survival.as_deref(),
            (dt.max(0.) * 1000.) as u32,
            &mut notes,
        );
        crate::creative::prepare(&mut input, survival.as_deref());
        #[cfg(feature = "combat")]
        if let Some(order) = shot {
            self.shoot_remote(&order);
            self.warn_remote_wear(survival.as_deref(), &mut notes);
        }
        let playing = survival
            .as_deref()
            .is_some_and(|s| s.mode == crate::survival::Mode::Survival);
        self.warn_hunger(playing, input.sprint_pressed, &mut notes);
        if playing && (self.life.dom.limits().sprint_blocked || self.life.hunger.is_eating()) {
            input.movement.sprint = false;
            input.sprint_pressed = false;
        }
        self.wear_and_glide_effects(&mut input, survival.as_deref(), &mut notes);
        self.note_remote_magnet(survival.as_deref());
        let now_ms = self.remote_space_ms();
        let own = survival.as_deref_mut();
        self.times.finish_part("input");
        let mut out = self.walk(&input, dt, now_ms, (held, hand), own, &mut notes);
        self.times.finish_part("player");
        self.step_remote_drops(dt);
        if spectating {
            return self.finish_spectator_frame(&input, &mut out, notes, dt);
        }
        self.aim_at_home(&mut out);
        // 选区权杖和扳手点掉的这一下，不再挖、放、开窗。
        if self.step_hand_tools(&input, &mut out, survival.as_deref(), &mut notes) {
            (out.action, input.use_pressed, input.use_held) = (None, false, false);
        }
        let held_by = survival.as_deref();
        let pre_break = self.remote_mine(&mut out.mining, out.target, &input, held_by, &mut notes);
        self.tick_motion_events(&out.report, &mut notes); // 升降台、弹跳垫与滑翔撞墙
        if let Some(landing) = out.report.landed {
            self.bounce_on_pad(&landing);
        }
        self.pick_remote_attack(&input, &out, dt);
        let mut ask = Default::default();
        self.run_build(&out, survival.as_deref_mut(), &mut notes); // 框选与蓝图
        #[cfg(feature = "factory")]
        self.run_remote_jobs((dt.max(0.) * 1000.) as u32);
        // 喂到工作犬或照料牲畜上的这次按键不再开门、开窗或放方块。
        let held_key = survival
            .as_deref()
            .and_then(|s| s.inv.held().map(|st| s.items.get(st.item).key.as_str()));
        if self.pick_remote_feed(&input, &out, held_key) {
            out.action = None;
        }
        #[cfg(feature = "factory")]
        let joined = (survival.is_some() && hand == Hand::Main)
            .then(|| self.join_remote_line(&mut out.action, out.target, held, &mut notes))
            .flatten();
        #[cfg(not(feature = "factory"))]
        let joined = None;
        let boat = self.pick_remote_boat(&input, &out, survival.as_deref());
        if boat {
            out.action = None;
        }
        if self.pick_remote_light(out.action, out.target, held) {
            out.action = None;
        }
        let villager = self.pick_remote_villager(&input, &out, survival.as_deref());
        if villager {
            out.action = None;
        }
        let area = self.use_area_builder(&input, survival.as_deref_mut(), &mut notes);
        if area {
            out.action = None;
        }
        if self.use_instrument(&input, out.target, survival.as_deref(), &mut notes) {
            out.action = None;
        }
        let fire = self.pick_remote_fire(out.action, survival.as_deref())
            || self.pick_remote_wand(input.use_pressed, out.target, survival.as_deref());
        let hive = self.pick_remote_hive(&input, &mut out, survival.as_deref(), &mut notes);
        let used = area || boat || villager || fire || hive || self.pick_remote_use(out.action);
        let used = used
            || matches!(out.action, Some(UseAction::Use(c))
                if self.pick_remote_chip(BlockPos::new(c.x, c.y, c.z), &mut notes));
        let rang = match out.action {
            // 门铃本机先响
            Some(UseAction::Use(c)) if !used => {
                let rang = self.use_utility(BlockPos::new(c.x, c.y, c.z), &mut notes);
                if rang {
                    self.push_remote_use(crate::remote::RemoteCmd::Interact { pos: c.to_array() });
                }
                rang
            }
            _ => false,
        };
        let used = used || rang;
        let used = used || self.pick_remote_deposit(&input, out.target, survival.as_deref());
        #[cfg(feature = "factory")]
        let used = used || self.pick_remote_card(out.action, survival.as_deref());
        let used = used || self.pick_remote_kit(out.action, survival.as_deref());
        #[cfg(feature = "factory")]
        let used = used || self.pick_remote_casting(out.action);
        let used =
            used || self.pick_remote_tool(input.use_pressed, out.target, survival.as_deref());
        let used =
            used || self.pick_remote_compass(input.use_pressed, out.action, survival.as_deref());
        let used = used || self.pick_remote_mainline(input.use_pressed, &out, survival.as_deref());
        #[cfg(feature = "vault")]
        let used = used
            || self.pick_remote_ore_compass(
                input.use_pressed,
                out.action,
                survival.as_deref(),
                &mut notes,
            );
        let used = used
            || self.pick_remote_base_farming(&input, &mut out, survival.as_deref(), &mut notes);
        // 手持面件右键宿主：开面件窗口，不开宿主自己的窗口。
        #[cfg(feature = "factory")]
        let cover = (!used)
            .then(|| self.pick_cover(out.action, out.target, survival.as_deref()))
            .flatten();
        #[cfg(feature = "factory")]
        let used = used || cover.is_some();
        let used = used || self.pick_remote_props(&input, &out, survival.as_deref());
        let used = used || self.pick_custom_use(&input, &out);
        if !used {
            ask = self.pick_window(&input, &out, survival.as_deref());
            // 点着箱子、工作台这类开窗方块时开窗优先，与单机一致。
            if ask.is_empty() {
                self.pick_remote_held(&input, &out, survival.as_deref());
            }
            #[cfg(feature = "vault")]
            self.ask_carried_vault(&input, &out, survival.as_deref(), &mut ask, &mut notes);
            let ms = (dt.max(0.) * 1000.) as u32;
            self.tick_remote_eating(&input, survival.as_deref(), ms);
        }
        // 空手点没搭完的多方块控制器：和单机一样开清单。
        #[cfg(feature = "factory")]
        if let Some(hit) = out
            .target
            .filter(|_| input.use_pressed && out.action.is_none() && held.is_none())
        {
            let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
            if self.controller_here(at) {
                ask.opened = Some(at);
            }
        }
        #[cfg(feature = "factory")]
        match &cover {
            // 按住不放也不再当成往这台里放料。
            Some(target) => self.swept = Some(target.pos),
            None => self.pick_remote_quick(&input, &out, survival.as_deref(), &mut ask),
        }
        #[cfg(feature = "factory")]
        if pouch {
            ask.opened = Some(crate::POUCH);
        }
        self.pick_custom_plain_use(&input, &out, &ask, held.is_none());
        let mut placed = joined;
        if let (Some(UseAction::Place(cell)), Some(block)) = (
            out.action,
            self.block_to_place(out.action, out.target, &out.camera, held),
        ) {
            let pos = BlockPos::new(cell.x, cell.y, cell.z);
            // 有玩家的放置带上朝向和手，由服务端选状态族变体；其余按名字放。
            let click = out
                .target
                .filter(|_| survival.is_some())
                .and_then(|hit| self.remote_click(pos, hit, &out.camera, (held, hand), block));
            // 半砖叠整格时服务端改的是被点的那一格，预测也改那一格。
            let (pos, block) = click
                .and_then(|_| self.stack_slab(out.target, block))
                .unwrap_or((pos, block));
            if self.adventure_allows_place(out.target, hand, survival.as_deref())
                && self.predict_remote_place(pos, block, click)
            {
                placed = Some(pos);
            }
        }
        self.times.finish_part("edit");
        let update = self.stream_around(&out.camera);
        self.times.finish_part("streamer");
        let events = self.dim.streamer.world_mut().drain_events();
        // 联机没有本地工厂：成形结构由收到的方块在本地认出，外壳同样合并成整板。
        #[cfg(feature = "factory")]
        if let Some(models) = self.dim.simulation.remote_models() {
            let touched = models.on_remote_events(self.dim.streamer.world(), &events);
            self.dim.streamer.remesh(touched);
        }
        self.times.finish_part("structures");
        self.note_rigs(&events);
        self.feed.publish(events);
        self.times.finish_part("rigs");
        let name = self.holding_name(survival.as_deref(), held);
        self.sync_look(survival.as_deref(), held);
        let alpha = self
            .remote_life
            .as_mut()
            .map_or(1.0, |state| state.interpolate(dt));
        let camera = match &mut self.remote_life {
            Some(life) => life.slip.follow(out.camera, dt),
            None => out.camera,
        };
        self.sound_settled();
        let space_mining = self.dim.spaces.take_block_cue();
        let fx_events = self.collect_fx_events(crate::fx_events::FxInputs {
            mining: out.mining,
            pre_break,
            placed,
            space_cue: space_mining,
            entered_liquid: out.report.entered_liquid,
            left_liquid: out.report.left_liquid,
            died: false,
            camera: &camera,
        });
        let mut shown = FrameOutput {
            camera,
            meshes: update.meshes,
            removed: update.removed,
            target: out.target,
            mining: out.mining,
            holding: name,
            drops: vec![],
            opened: ask.opened,
            opened_vault: ask.vault,
            notices: notes,
            chest: ask.chest,
            furnace: ask.furnace,
            #[cfg(feature = "farm")]
            basket,
            #[cfg(feature = "factory")]
            sorter: None,
            #[cfg(feature = "factory")]
            cover,
            #[cfg(feature = "factory")]
            tank: ask.tank,
            #[cfg(feature = "factory")]
            label: self.remote_label_request(&input, survival.as_deref(), out.target),
            vitals: self.vitals_view(),
            died: None,
            placed,
            space_mining,
            bench: ask.bench,
            enchant: None,
            environment: self.environment_view(),
            actors: self.actor_instances(alpha),
            fx_events,
        };
        self.show_opened(&mut shown);
        self.times.finish_part("actors");
        (shown, true)
    }
}
