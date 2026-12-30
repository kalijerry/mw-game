//! 界面这一帧攒下的操作发给服务端，并按需重新取容器内容。

#[cfg(feature = "factory")]
use super::machine;
#[cfg(feature = "vault")]
use super::vault;
use super::BOX_POLL_SECS;
use crate::voxel_app::wire::Wire;
use mw_net_glue::{session_cmd, window_cmd};
use mw_play::{RemoteCmd, Tell};

impl Wire<'_> {
    /// 每帧在界面处理完输入之后调用。
    pub(crate) fn forward(&mut self, dt: f32) {
        // 窗口里的格子操作经共用的翻译层变成动作，背包与箱格动作都按序发给服务端。
        let window = self.vui.window();
        #[cfg(test)]
        mw_net_glue::fail_on_lost_ops();
        // 丢出的方向取发出这一刻的视线。
        let aim = self.game.throw_aim();
        let ops = self.vui.ui.take_slot_ops();
        #[cfg(feature = "farm")]
        let (basket_slot, actions) = match self.vui.open_basket_slot() {
            Some(slot) => (Some(slot), Vec::new()),
            None => (None, crate::voxel_ui::translate_each(&ops, window)),
        };
        #[cfg(not(feature = "farm"))]
        let actions = crate::voxel_ui::translate_each(&ops, window);
        // 箱子或熔炉窗口里有翻不成命令的操作（如整格快速移入熔炉）：本机的预测服务端不认，落定后重取内容覆盖。
        let boxed = self.vui.open_box_pos().is_some();
        #[cfg(feature = "farm")]
        let boxed_miss = basket_slot.is_none() && boxed && actions.len() < ops.len();
        #[cfg(not(feature = "farm"))]
        let boxed_miss = boxed && actions.len() < ops.len();
        if boxed_miss {
            self.inv.chest_dirty = true;
        }
        #[cfg(feature = "farm")]
        let mut cmds: Vec<RemoteCmd> = match basket_slot {
            Some(slot) => self.vui.translate_basket_ops(slot, &ops, aim),
            None => actions
                .into_iter()
                .chain(self.vui.take_disposal())
                .chain(self.vui.take_refill())
                .filter_map(|action| window_cmd(action, aim))
                .collect(),
        };
        #[cfg(feature = "farm")]
        if basket_slot.is_some() {
            cmds.extend(
                self.vui
                    .take_refill()
                    .into_iter()
                    .filter_map(|action| window_cmd(action, aim)),
            );
        }
        #[cfg(not(feature = "farm"))]
        let mut cmds: Vec<RemoteCmd> = actions
            .into_iter()
            .chain(self.vui.take_disposal())
            .chain(self.vui.take_refill())
            .filter_map(|action| window_cmd(action, aim))
            .collect();
        if let Some((pos, op)) = self.vui.take_lock_cmd() {
            cmds.push(RemoteCmd::Container {
                pos: [pos.x, pos.y, pos.z],
                kind: op.kind,
                slot: op.slot,
                count: op.count,
            });
            #[cfg(feature = "factory")]
            if self.vui.open_machine_pos() == Some(pos) {
                self.inv.machine.dirty = true;
            }
        }
        if cmds.iter().any(|c| {
            matches!(
                c,
                RemoteCmd::Container { .. } | RemoteCmd::FillGrid { .. } | RemoteCmd::ChainCraft(_)
            )
        }) {
            self.inv.chest_dirty = true;
        }
        // 蓝图和批量套配方排着的机器查询，不占开窗那一路。
        #[cfg(feature = "factory")]
        for pos in self.game.take_remote_queries() {
            self.session.query_machine(pos);
        }
        #[cfg(feature = "factory")]
        for pos in self.game.take_remote_chest_queries() {
            self.session.query_chest(pos);
        }
        // 同帧切换到名单卡并右键时，让服务端先看到正确的主手。
        cmds.extend(self.game.remote_select_cmd());
        cmds.extend(self.game.remote_use_cmds());
        cmds.extend(self.game.remote_attack_cmd());
        cmds.extend(
            self.game
                .remote_pickups_limited((dt * 1000.) as u32, self.session.auto_pickup_limit()),
        );
        for cmd in cmds {
            let tell = cmd.tell();
            let traced = self.session.ops().enabled();
            let target = traced.then(|| self.game.seen_target(&cmd)).flatten();
            if let Some(key) = self.session.send_seen(session_cmd(cmd), target) {
                self.inv.pending.insert(key);
                if tell != Tell::Quiet {
                    self.inv.tell.insert(key, super::Feedback::Normal(tell));
                }
            }
        }
        // 右键了箱子：向服务端要内容，到了再开窗。
        if let Some(pos) = self.vui.take_chest_request() {
            self.session.query_chest([pos.x, pos.y, pos.z]);
            self.inv.awaiting_chest = Some(pos);
        }
        let idle = self.vui.open_box_pos().is_none();
        self.inv.look(self.session, self.game, idle, dt);
        #[cfg(feature = "factory")]
        {
            let idle = self.vui.open_machine_pos().is_none();
            self.inv.look_machine(self.session, self.game, idle, dt);
        }
        #[cfg(feature = "factory")]
        machine::forward(self.session, self.vui, self.inv, self.notices, dt);
        #[cfg(feature = "vault")]
        vault::forward(self.session, self.vui, self.inv, dt);
        // 熔炉窗口开着：本机按同一条规则往前推，量表才走动；隔一阵向服务端要一次，以它为准。
        if let Some(pos) = self.vui.open_furnace_pos() {
            self.game.step_remote_furnace(pos, (dt * 1000.) as u64);
        }
        // 其他人也能给正在查看的箱子上锁。操作在服务端立即过锁，闲置窗口定期收起。
        if boxed {
            self.inv.box_poll += dt;
        } else {
            self.inv.box_poll = 0.0;
        }
        if !self.inv.pending.is_empty() {
            return;
        }
        if self.inv.box_poll >= BOX_POLL_SECS {
            self.inv.box_poll = 0.0;
            self.inv.chest_dirty = true;
        }
        // 箱子窗口里的操作都落定了：重新取服务端内容，覆盖本机预测。
        match self.vui.open_box_pos() {
            Some(pos) if self.inv.chest_dirty => {
                self.inv.chest_dirty = false;
                self.inv.box_poll = 0.;
                self.session.query_chest([pos.x, pos.y, pos.z]);
            }
            None => self.inv.chest_dirty = false,
            _ => {}
        }
        let Some((creative, data)) = self.inv.latest.take() else {
            return;
        };
        #[cfg(feature = "vault")]
        {
            self.inv.adopted = Some((creative, data.clone()));
        }
        match self.vui.ui.adopt_server_inventory(&data, creative) {
            Ok(selected) => self.game.adopt_server_selection(selected),
            Err(e) => eprintln!("服务端背包无法装入：{e}"),
        }
    }
}
