//! 从 `circuit` 拆出：`show`、`advance`、`use_state_block` 等。

use super::*;

impl Circuits {
    /// 把一格换成 `piece` 的样子。写不成就留到下次更新外观时再试。
    pub(crate) fn show(
        &mut self,
        streamer: &mut ChunkStreamer,
        registry: &Registry,
        at: Cell,
        piece: Piece,
    ) {
        let pos = BlockPos::new(at[0], at[1], at[2]);
        let Some(id) = self.pieces.id(piece) else {
            return;
        };
        let world = streamer.world_mut();
        if world.block(pos).is_some() && world.set_block_with(pos, id, registry).is_some() {
            // 立即记下，不等下一帧的事件报回来。
            self.site.edit(at, Some(piece));
        } else {
            self.site.recheck([at]);
        }
    }

    /// 推进到 `now_ms`，把外观写回世界，返回刚收到信号的受控方块。
    pub(crate) fn advance(
        &mut self,
        (streamer, simulation): (&mut ChunkStreamer, &mut Host),
        registry: &Registry,
        feet: &[Cell],
        now_ms: u64,
    ) -> Vec<Cell> {
        self.hear_factory(simulation);
        self.hear_vault(simulation, now_ms);
        let out = self.site.advance(now_ms, feet);
        self.tell_factory(simulation, &out);
        self.tell_hoppers(simulation);
        for (at, piece) in out.writes {
            self.show(streamer, registry, at, piece);
        }
        for c in &out.signals {
            let pos = BlockPos::new(c.cell[0], c.cell[1], c.cell[2]);
            let id = streamer.world().block(pos);
            let siren = id.and_then(|id| registry.def(id));
            if siren.is_some_and(|d| d.name == "base:alarm_siren") && (c.old > 0) != (c.new > 0) {
                let on = c.new > 0;
                self.heard.push(PackEvent::SirenSignal { pos, on });
            }
        }
        let lit = out.signals.iter().filter(|c| c.old == 0 && c.new > 0);
        lit.map(|c| c.cell).collect()
    }
}

impl VoxelGame {
    /// 右键换状态的方块：木门、电路、开合件、谜题与实用方块，依次试。
    pub(crate) fn use_state_block(
        &mut self,
        at: BlockPos,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        self.life_toggle_door(at)
            || self.use_circuit(at)
            || self.use_chip(at, notes)
            || self.use_openable(at, survival, notes)
            || self.use_ruin_door(at, survival, notes)
            || self.use_ruin_archive(at, notes)
            || self.use_puzzle(at, survival, notes)
    }

    /// 右键 `at`：是能右键的电路方块则换过去并返回真。
    pub(super) fn use_circuit(&mut self, at: BlockPos) -> bool {
        let pieces = self.dim.circuit.pieces.clone();
        let now = self.dim.streamer.world().block(at);
        let next = now.and_then(|id| pieces.get(id));
        let Some(id) = next
            .and_then(mw_circuit::activate)
            .and_then(|p| pieces.id(p))
        else {
            return false;
        };
        let reg = self.registry.clone();
        self.dim.streamer.world_mut().set_block_with(at, id, &*reg);
        self.dim.streamer.mark_interactive(at);
        true
    }

    /// 每帧一次：报告这一帧的方块变化，再推进到 `now_ms`。
    pub(crate) fn step_circuit(&mut self, events: &[WorldEvent], now_ms: u64) {
        let feet = self.player.body.pos.to_array().map(|v| v.floor() as Coord);
        let senses = self.circuit_senses();
        let dim = &mut self.dim;
        dim.circuit.site.sense(senses);
        dim.circuit.note(dim.streamer.world(), events);
        let world = (&mut dim.streamer, &mut dim.simulation);
        let lit = dim.circuit.advance(world, &self.registry, &[feet], now_ms);
        // 炸药从没信号变成有信号的那一刻点着。
        if !lit.is_empty() {
            self.ignite_charges(&lit, mw_mod_blast::SIGNAL_FUSE_MS);
        }
    }
}
