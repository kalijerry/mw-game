//! 面件与直插方块的设置窗口：按现有设置摆表单，应用时换回设置文本。
//!
//! 写入走 `VoxelGame::configure_pipe`，与联机共用同一套文本。联机时直插方块的现值由服务端给；
//! 面件窗口读不到现值，按默认值打开。

use super::VoxelUi;
use mw_items::ItemId;
use mw_play::sorter_api::cover::{
    cover_item, inline_item, parse_cover, parse_inline, CoverTarget, CoverWant, InlineWant,
};
use mw_play::VoxelGame;
use mw_ui::i18n::{tr, tr_args};
use mw_ui::{FormChoice, FormField, FormValue, UiAction};
use mw_world::BlockPos;

/// 窗口对应的是什么，应用时按它解读各字段。
#[derive(Clone, Debug)]
pub(super) enum FormTarget {
    Cover(CoverTarget),
    Inline(BlockPos, &'static str),
}

const DIRS: [&str; 2] = ["push", "pull"];
const MODES: [&str; 3] = ["topup", "exact", "keep"];
const SOURCES: [&str; 3] = ["stock", "progress", "working"];
const LIST_CAP: usize = 9;
const EXITS: usize = 5;

fn choice(label: &str, prefix: &str, names: &[&str], current: &str) -> FormField {
    FormField::Choice {
        label: tr(label),
        options: names.iter().map(|n| tr(&format!("{prefix}.{n}"))).collect(),
        at: names.iter().position(|n| *n == current).unwrap_or(0),
    }
}

fn number(label: &str, value: u32, min: u32, max: u32) -> FormField {
    FormField::Number {
        label: tr(label),
        value: value.clamp(min, max),
        min,
        max,
    }
}

/// `cover_push_t2` 之类的级别后缀。
fn tier(item: &str) -> u8 {
    item.rsplit_once("_t")
        .and_then(|(_, t)| t.parse().ok())
        .unwrap_or(0)
}

impl VoxelUi {
    /// 手持面件右键了一个面：单机按现有设置摆表单，联机按默认值。
    pub(super) fn open_cover(&mut self, game: &mut VoxelGame, target: CoverTarget) {
        let lines = if self.local.online {
            Vec::new()
        } else {
            game.pipe_config(target.pos)
        };
        let current = lines
            .iter()
            .filter_map(|l| parse_cover(l))
            .find(|c| c.face == target.face)
            .and_then(|c| c.want);
        let dir = |pull: bool| DIRS[usize::from(pull)];
        let dir_field = |pull| choice("ui.cover.dir", "ui.cover.dir", &DIRS, dir(pull));
        let items_field = |items: Vec<ItemId>, cap| FormField::Items {
            label: tr("ui.cover.items"),
            items,
            cap,
        };
        let reg = self.ui.items();
        let ids =
            |keys: &[&str]| -> Vec<ItemId> { keys.iter().filter_map(|k| reg.id(k)).collect() };
        let item = target.item.as_str();
        let fields = if item.starts_with("cover_push") {
            let (pull, keys) = match &current {
                Some(CoverWant::Push { pull, keys, .. }) => (*pull, ids(keys)),
                _ => (false, Vec::new()),
            };
            vec![dir_field(pull), items_field(keys, LIST_CAP)]
        } else if item.starts_with("cover_pump") {
            let pull = matches!(current, Some(CoverWant::Pump { pull: true, .. }));
            vec![dir_field(pull)]
        } else if item == "cover_meter" {
            let (pull, mode, n, keys) = match &current {
                Some(CoverWant::Meter { pull, mode, n, key }) => (*pull, *mode, *n, ids(&[key])),
                _ => (false, MODES[0], 1, Vec::new()),
            };
            vec![
                dir_field(pull),
                choice("ui.cover.mode", "ui.cover.mode", &MODES, mode),
                number("ui.cover.count", n, 1, 999),
                items_field(keys, 1),
            ]
        } else if item == "cover_signal" {
            let source = match current {
                Some(CoverWant::Signal(s)) => s,
                _ => SOURCES[0],
            };
            vec![choice(
                "ui.cover.source",
                "ui.cover.source",
                &SOURCES,
                source,
            )]
        } else {
            let need = match current {
                Some(CoverWant::Switch(n)) => u32::from(n),
                _ => 1,
            };
            vec![number("ui.cover.threshold", need, 0, 15)]
        };
        let title = tr_args(
            "ui.cover.title",
            &[("face", &tr(&format!("ui.cover.face.{}", target.face)))],
        );
        self.show_form(title, fields, true, FormTarget::Cover(target));
    }

    /// 直插方块的窗口：`config` 是这一格现有的设置文本行。
    pub(super) fn show_inline(&mut self, pos: BlockPos, device: &'static str, config: &[String]) {
        let reg = self.ui.items();
        let mut allow: Vec<ItemId> = Vec::new();
        let mut shares = Vec::new();
        let mut count = 0;
        for want in config.iter().filter_map(|l| parse_inline(l)) {
            match want {
                InlineWant::Allow(keys) => {
                    allow = keys.iter().filter_map(|k| reg.id(k)).collect();
                }
                InlineWant::Count(_, n) => count = n,
                InlineWant::Share(s) => shares = s,
            }
        }
        let list = FormField::Items {
            label: tr("ui.cover.items"),
            items: allow,
            cap: LIST_CAP,
        };
        let fields = match device {
            "base:inline_splitter" => (0..EXITS)
                .map(|i| FormField::Number {
                    label: tr_args("ui.list.row.exit", &[("n", &(i + 1).to_string())]),
                    value: u32::from(shares.get(i).copied().unwrap_or(1)),
                    min: 1,
                    max: 16,
                })
                .collect(),
            "base:inline_regulator" => vec![list, number("ui.cover.count", count, 0, 64)],
            _ => vec![list],
        };
        let title = tr(&format!(
            "ui.inline.title.{}",
            &device["base:inline_".len()..]
        ));
        self.show_form(title, fields, false, FormTarget::Inline(pos, device));
    }

    fn show_form(
        &mut self,
        title: String,
        fields: Vec<FormField>,
        removable: bool,
        target: FormTarget,
    ) {
        let listed = fields.iter().flat_map(|f| match f {
            FormField::Items { items, .. } => items.clone(),
            _ => Vec::new(),
        });
        let bag = &self.ui.player().inv;
        let held = (0..bag.len()).filter_map(|i| bag.get(i).map(|s| s.item));
        let mut candidates: Vec<ItemId> = Vec::new();
        for id in held.chain(listed) {
            if !candidates.contains(&id) {
                candidates.push(id);
            }
        }
        self.ui.ui.open_form(title, fields, candidates, removable);
        self.form_at = Some(target);
        self.ui.notify(UiAction::Opened);
    }

    /// 表单点了应用或取下：换成设置文本写进去，返回给玩家看的提示。
    pub fn apply_form(&mut self, game: &mut VoxelGame, form: FormChoice) -> String {
        let Some(target) = self.form_at.take() else {
            return String::new();
        };
        let (pos, specs) = match self.form_specs(&target, &form) {
            Ok(specs) => specs,
            Err(note) => return note,
        };
        for spec in specs {
            if self.local.online {
                self.local.machine_cmds.push(super::machine::MachineCmd {
                    pos: [pos.x, pos.y, pos.z],
                    kind: super::machine::KIND_CONFIGURE,
                    item: spec,
                    count: 1,
                });
            } else if let Err(e) = game.configure_pipe(pos, &spec) {
                return tr_args("desk.vui.sorter_failed", &[("err", &e)]);
            }
        }
        tr("desk.vui.sorter_applied")
    }

    fn form_specs(
        &self,
        target: &FormTarget,
        form: &FormChoice,
    ) -> Result<(BlockPos, Vec<String>), String> {
        let reg = self.ui.items();
        let keys = |v: Option<&FormValue>| -> Vec<String> {
            match v {
                Some(FormValue::Items(ids)) => {
                    ids.iter().map(|&i| reg.get(i).key.clone()).collect()
                }
                _ => Vec::new(),
            }
        };
        let at = |i: usize| match form.values.get(i) {
            Some(FormValue::Choice(v)) => *v,
            _ => 0,
        };
        let num = |v: Option<&FormValue>| match v {
            Some(FormValue::Number(n)) => *n,
            _ => 0,
        };
        match target {
            FormTarget::Cover(t) => {
                if form.remove {
                    return Ok((t.pos, vec![cover_item(t.face, None)]));
                }
                let item = t.item.as_str();
                let pull = at(0) == 1;
                let listed = keys(form.values.last());
                let listed: Vec<&str> = listed.iter().map(String::as_str).collect();
                let want = if item.starts_with("cover_push") {
                    CoverWant::Push {
                        pull,
                        tier: tier(item),
                        keys: listed,
                    }
                } else if item.starts_with("cover_pump") {
                    CoverWant::Pump {
                        pull,
                        tier: tier(item),
                    }
                } else if item == "cover_meter" {
                    let Some(&key) = listed.first() else {
                        return Err(tr("ui.cover.need_item"));
                    };
                    CoverWant::Meter {
                        pull,
                        mode: MODES[at(1).min(MODES.len() - 1)],
                        n: num(form.values.get(2)),
                        key,
                    }
                } else if item == "cover_signal" {
                    CoverWant::Signal(SOURCES[at(0).min(SOURCES.len() - 1)])
                } else {
                    CoverWant::Switch(num(form.values.first()).min(15) as u8)
                };
                Ok((t.pos, vec![cover_item(t.face, Some(&want))]))
            }
            FormTarget::Inline(pos, device) => {
                if *device == "base:inline_splitter" {
                    let shares = form.values.iter().map(|v| num(Some(v)) as u8).collect();
                    return Ok((*pos, vec![inline_item(&InlineWant::Share(shares))]));
                }
                let listed = keys(form.values.first());
                let names: Vec<&str> = listed.iter().map(String::as_str).collect();
                let mut specs = vec![inline_item(&InlineWant::Allow(names.clone()))];
                if *device == "base:inline_regulator" {
                    let n = num(form.values.get(1));
                    specs.extend(names.iter().map(|k| inline_item(&InlineWant::Count(k, n))));
                }
                Ok((*pos, specs))
            }
        }
    }
}
