//! 点击一侧：右键时记下意图，内容到了交给 [`resolve`]。

use super::{resolve, Ask, HandStack, QuickReply};
use crate::remote::open::WindowAsk;
use crate::survival::Survival;
use crate::VoxelGame;
use mw_actions::factory::machine_tier;
use mw_factory_host::{MachineWindow, PipeWindow};
use mw_items::ItemId;
use mw_machine::FACE_STEPS;
use mw_player::{FrameInput, FrameOutput, UseAction};
use mw_world::{delta3, BlockId, BlockPos, BlockRegistry};

impl VoxelGame {
    /// 不经窗口给 `pos` 处的机器发一条设置；单机返回 `false`。
    pub(crate) fn remote_configure(&mut self, pos: BlockPos, spec: String) -> bool {
        let Some(edits) = self.remote_edits.as_mut() else {
            return false;
        };
        let note = String::new();
        edits.sync.quick.insert(pos, Ask::Arrow { spec, note });
        // 命令要等内容到了才发，这里没有开窗，得自己把查询发出去。
        edits.sync.queries.push([pos.x, pos.y, pos.z]);
        true
    }

    /// 本帧右键（或按住扫到新的一格）是不是一次快速操作：是就记下意图，并把要查询的机器写进 `ask`。
    pub(crate) fn pick_remote_quick(
        &mut self,
        input: &FrameInput,
        out: &FrameOutput,
        survival: Option<&Survival<'_>>,
        ask: &mut WindowAsk,
    ) {
        if let Some(pos) = ask.opened.or(ask.chest) {
            self.forget_quick(pos);
        }
        if !input.use_held {
            self.swept = None;
        }
        let Some(hit) = out.target.filter(|_| input.use_pressed || input.use_held) else {
            return;
        };
        let pos = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let swept = !input.use_pressed;
        if swept && self.swept == Some(pos) {
            return;
        }
        self.swept = Some(pos);
        let Some(s) = survival else { return };
        let held = s.inv.held();
        // 整体搬迁器自己处理这次右键；再当成往机器里放料，会开出一个机器已经被搬走的空窗口。
        if held.is_some_and(|h| mw_sandbox::mover::is_mover(&s.items.get(h.item).key)) {
            return;
        }
        let wrench = held.is_some_and(|h| s.items.get(h.item).key == crate::arrow_use::ARROW_ITEM);
        // 扳手点管线设流向；管线不一定开得出窗口，单独认。
        let sneak = input.movement.sneak;
        if let Some((spec, note)) = self.remote_arrow(pos, sneak).filter(|_| wrench) {
            if let Some(edits) = self.remote_edits.as_mut().filter(|_| !swept) {
                edits.sync.quick.insert(pos, Ask::Arrow { spec, note });
                ask.opened = Some(pos);
            }
            return;
        }
        if self.is_crafter_at(pos) {
            if !wrench {
                return;
            }
            let want = if sneak && !swept {
                Ask::Copy
            } else if !sneak && (self.copied_crafter.is_some() || self.copied_recipe.is_some()) {
                Ask::Use {
                    upgrade: false,
                    hand: None,
                    wrench: true,
                    face: None,
                    swept,
                }
            } else {
                return;
            };
            if let Some(edits) = self.remote_edits.as_mut() {
                edits.sync.quick.insert(pos, want);
                edits.sync.chest_queries.push([pos.x, pos.y, pos.z]);
                ask.chest = None;
            }
            return;
        }
        // 能不能算机器，与开窗用同一套判断；潜行时本机不给 `Use`，所以自己按方块问。
        let candidate = self
            .pick_remote_window(Some(UseAction::Use(hit.cell)))
            .opened;
        // 工艺结构控制器成形后直接打开机器窗口，允许手持原料右键投料或空手潜行取货；
        // 未成形时服务端返回 PlanSheet，resolve 会退回正常开窗。
        let is_process = self
            .block(pos)
            .and_then(|id| self.registry.def(id))
            .is_some_and(|d| mw_factory_host::is_process_controller(&d.name));
        if candidate.is_none() || (self.controller_here(pos) && !is_process) {
            return;
        }
        let want = if input.movement.sneak {
            match held {
                None => Ask::Take,
                Some(_) if wrench && !swept => Ask::Copy,
                Some(_) => return,
            }
        } else {
            let used = swept || matches!(out.action, Some(UseAction::Use(c)) if c == hit.cell);
            let hand = held.filter(|h| h.data.is_none()).map(|h| HandStack {
                key: s.items.get(h.item).key.clone(),
                name: crate::i18n::item_def_name(s.items.get(h.item)),
                count: h.count,
            });
            if !used || hand.is_none() {
                return;
            }
            let normal = delta3(hit.normal.to_array(), [0; 3]);
            let upgrade = held.is_some_and(|h| self.is_higher_tier(h.item, pos));
            Ask::Use {
                upgrade,
                hand,
                wrench,
                face: FACE_STEPS.iter().position(|&step| step == normal),
                swept,
            }
        };
        if let Some(edits) = self.remote_edits.as_mut() {
            edits.sync.quick.insert(pos, want);
            ask.opened = Some(pos);
        }
    }

    /// 手里的物品放下来是不是 `pos` 那台机器的更高档。
    fn is_higher_tier(&self, item: ItemId, pos: BlockPos) -> bool {
        let family = |id: BlockId| {
            let def = self.registry.def(id)?;
            let (space, rest) = def.name.split_once(':')?;
            let own = rest.split_once(':').map_or(rest, |(base, _)| base);
            Some(format!("{space}:{}", mw_world::glow::base_name(own)))
        };
        let new = self.bindings.block_of(item).and_then(family);
        let old = self.block(pos).and_then(family);
        let (Some(new), Some(old)) = (new, old) else {
            return false;
        };
        let (new, old) = (machine_tier(&new), machine_tier(&old));
        new.0 == old.0 && new.1 > old.1
    }

    fn forget_quick(&mut self, pos: BlockPos) {
        if let Some(edits) = self.remote_edits.as_mut() {
            edits.sync.quick.remove(&pos);
        }
    }

    /// 服务端的机器内容到了（面件前缀已去掉）。这一格记着快速操作就按内容执行。
    pub fn remote_quick(&mut self, pos: BlockPos, data: Option<&[u8]>) -> QuickReply {
        let ask = self
            .remote_edits
            .as_mut()
            .and_then(|e| e.sync.quick.remove(&pos));
        let Some(ask) = ask else {
            return QuickReply::Open;
        };
        let data = data.and_then(|d| crate::LockWindow::window(d).ok());
        let data = data.map(|(_, d)| d);
        let window = data.and_then(|d| MachineWindow::decode(d).ok());
        let pipe = data
            .filter(|d| PipeWindow::is_pipe(d))
            .and_then(|d| PipeWindow::decode(d).ok());
        match ask {
            Ask::Setup { lines, tries } => {
                if window.is_none() && pipe.is_none() {
                    self.retry_setup(pos, lines.clone(), tries);
                }
                return super::apply_lines(&lines_for(window.as_ref(), &lines));
            }
            Ask::Read { index } => {
                let lines = match (&window, pipe) {
                    (Some(w), _) => super::setting_lines(w),
                    (None, Some(p)) => {
                        let kept = p.lines.into_iter().filter(|l| !l.ends_with(':'));
                        kept.collect()
                    }
                    (None, None) => Vec::new(),
                };
                self.record_setting(index, &lines);
                return super::apply_lines(&[]);
            }
            _ => {}
        }
        if matches!(ask, Ask::Copy) {
            self.copied_crafter = None;
        }
        if matches!(ask, Ask::Use { wrench: true, .. })
            && self.copied_recipe.is_none()
            && self.copied_crafter.is_some()
            && window.is_some()
        {
            return QuickReply::Done {
                cmds: Vec::new(),
                notes: vec![crate::i18n::tr("play.quick.paste_refused")],
            };
        }
        resolve(ask, window.as_ref(), &mut self.copied_recipe)
    }

    /// 机器查询失败：丢掉这一格记着的意图。
    pub fn remote_quick_failed(&mut self, pos: BlockPos) {
        self.forget_quick(pos);
    }
}

/// 只留这台机器做得了的配方行；不是机器时原样。
fn lines_for(window: Option<&MachineWindow>, lines: &[String]) -> Vec<String> {
    let offers = |line: &String| {
        let Some(w) = window else {
            return true;
        };
        match mw_factory_host::parse_recipe(line) {
            Some(Some(id)) => w.recipes.iter().any(|r| r.id == id),
            Some(None) => !w.recipes.is_empty(),
            None => true,
        }
    };
    lines.iter().filter(|l| offers(l)).cloned().collect()
}
