//! 详情区和授权框正文：先排成一行行文字与按钮，点击、聚焦和绘制都用同一份。

use super::{NativeLibrary, PackRow, ShaderPackView, Tab, Target};
use crate::i18n::{tr, tr_args};

/// 一行的高度。
pub(super) const LINE_H: f32 = 18.0;
/// 按钮行的高度。
pub(super) const BUTTON_H: f32 = 28.0;

/// 文字的语气。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    Normal,
    Muted,
    Heading,
    Warn,
}

/// 正文里的一个按钮。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Button {
    pub(super) target: Target,
    pub(super) label: String,
    pub(super) enabled: bool,
}

/// 排版前的一段内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Block {
    Text(String, Tone),
    Buttons(Vec<Button>),
    Field(super::Parameter),
}

/// 排版后的一行。
pub(super) type Line = Block;

/// 按可用宽度折行。
pub(super) fn wrap(blocks: Vec<Block>, width: f32) -> Vec<Line> {
    let mut out = Vec::new();
    for block in blocks {
        match block {
            Block::Text(text, tone) => {
                let lines =
                    crate::title::wrap_measured(&text, width, &crate::measure::FallbackMeasure);
                out.extend(lines.into_iter().map(|l| Block::Text(l, tone)));
            }
            buttons => out.push(buttons),
        }
    }
    out
}

pub(super) fn height(line: &Line) -> f32 {
    match line {
        Block::Text(..) => LINE_H,
        Block::Buttons(_) => BUTTON_H,
        Block::Field(_) => 32.0,
    }
}

fn button(target: Target, key: &str, enabled: bool) -> Button {
    Button {
        target,
        label: tr(key),
        enabled,
    }
}

fn text(key: &str, tone: Tone) -> Block {
    Block::Text(tr(key), tone)
}

/// 详情页签下面的内容。
pub(super) fn detail(view: &ShaderPackView, pack: &PackRow, tab: Tab) -> Vec<Block> {
    let mut out = Vec::new();
    match tab {
        Tab::Effects => {
            if pack.effects.is_empty() {
                let key = if pack.builtin {
                    "shaderpack.effects.builtin"
                } else {
                    "shaderpack.effects.none"
                };
                out.push(text(key, Tone::Muted));
            }
            for e in &pack.effects {
                out.push(Block::Text(
                    tr_args("shaderpack.pair", &[("name", &e.name), ("value", &e.state)]),
                    Tone::Normal,
                ));
            }
        }
        Tab::Native => native(pack, &mut out),
        Tab::Diagnostics => {
            if pack.diagnostics.is_empty() {
                out.push(text("shaderpack.diagnostics.none", Tone::Muted));
            }
            out.extend(
                pack.diagnostics
                    .iter()
                    .map(|d| Block::Text(d.clone(), Tone::Normal)),
            );
        }
    }
    if let super::Availability::Unavailable(why) = &view.import {
        out.push(Block::Text(why.clone(), Tone::Muted));
    }
    out
}

/// 一项功能和它是不是必需。
pub(super) fn uses(library: &NativeLibrary) -> String {
    library
        .uses
        .iter()
        .map(|u| {
            let need = tr(if u.required {
                "shaderpack.native.required"
            } else {
                "shaderpack.native.optional"
            });
            tr_args("shaderpack.use", &[("name", &u.name), ("need", &need)])
        })
        .collect::<Vec<_>>()
        .join(&tr("shaderpack.list_sep"))
}

fn native(pack: &PackRow, out: &mut Vec<Block>) {
    if pack.libraries.is_empty() {
        out.push(text("shaderpack.native.none", Tone::Muted));
    }
    for library in &pack.libraries {
        let id = library.id().to_owned();
        out.push(Block::Text(id.clone(), Tone::Heading));
        out.push(Block::Text(
            tr_args("shaderpack.native.uses", &[("uses", &uses(library))]),
            Tone::Normal,
        ));
        let deps = library.files.len().saturating_sub(1).to_string();
        out.push(Block::Text(
            tr_args("shaderpack.native.deps", &[("count", &deps)]),
            Tone::Normal,
        ));
        out.push(text(library.grant.key(), Tone::Muted));
        if let Some(why) = &library.blocked {
            out.push(Block::Text(why.clone(), Tone::Warn));
        }
        let mut row = vec![button(
            Target::Review(id.clone()),
            "shaderpack.button.review",
            true,
        )];
        if library.grant.revocable() {
            row.push(button(
                Target::Revoke(Some(id)),
                "shaderpack.button.revoke",
                true,
            ));
        }
        out.push(Block::Buttons(row));
        shared(library, out);
    }
    let any = pack
        .libraries
        .iter()
        .any(|l| l.grant.revocable() || l.files.iter().any(|f| f.allowed));
    let mut row = Vec::new();
    if any {
        row.push(button(
            Target::Revoke(None),
            "shaderpack.button.revoke_pack",
            true,
        ));
    }
    if !pack.libraries.is_empty() {
        row.push(button(
            Target::RevokeAll,
            "shaderpack.button.revoke_all",
            true,
        ));
    }
    if !row.is_empty() {
        out.push(Block::Buttons(row));
    }
}

/// 已经允许过的共用依赖可以单独撤销，撤了带着它的主库都停。
fn shared(library: &NativeLibrary, out: &mut Vec<Block>) {
    for f in &library.files {
        if f.allowed && f.role == super::FileRole::Dependency {
            out.push(Block::Buttons(vec![Button {
                target: Target::Revoke(Some(f.path.clone())),
                label: tr_args("shaderpack.button.revoke_file", &[("file", &f.path)]),
                enabled: true,
            }]));
        }
    }
}
