//! 授权框里写什么。文案按决策 0021 和 Issue #7750：一份主库问一次，加载它带进来的
//! 文件一起列明，风险如实写。

use super::body::{Block, Tone};
use super::{ChangeKind, FileRole, NativeLibrary, PackRow, Publisher};
use crate::i18n::{tr, tr_args};

fn pair(name_key: &str, value: &str) -> Block {
    Block::Text(
        tr_args(
            "shaderpack.pair",
            &[("name", &tr(name_key)), ("value", value)],
        ),
        Tone::Normal,
    )
}

fn publisher(p: &Publisher) -> String {
    match p {
        Publisher::Unsigned => tr("shaderpack.publisher.unsigned"),
        Publisher::Unverified(who) => tr_args("shaderpack.publisher.unverified", &[("who", who)]),
        Publisher::Verified(who) => tr_args("shaderpack.publisher.verified", &[("who", who)]),
        Publisher::Invalid => tr("shaderpack.publisher.invalid"),
    }
}

/// 授权框正文，从摘要到逐个文件。
pub(super) fn body(pack: &PackRow, library: &NativeLibrary) -> Vec<Block> {
    let mut out = Vec::new();
    if let Some(why) = &library.blocked {
        out.push(Block::Text(why.clone(), Tone::Warn));
    }
    if library.publisher == Publisher::Invalid {
        out.push(Block::Text(tr("shaderpack.publisher.invalid"), Tone::Warn));
    }
    let deps = library.files.len().saturating_sub(1).to_string();
    let mut summary = tr_args(
        "shaderpack.consent.summary",
        &[("uses", &super::body::uses(library)), ("count", &deps)],
    );
    summary.push(' ');
    summary.push_str(&tr(if library.required() {
        "shaderpack.consent.required"
    } else {
        "shaderpack.consent.optional"
    }));
    out.push(Block::Text(summary, Tone::Normal));
    out.push(Block::Text(tr("shaderpack.consent.risk"), Tone::Warn));
    if !library.changes.is_empty() {
        out.push(Block::Text(tr("shaderpack.consent.changes"), Tone::Heading));
        for c in &library.changes {
            let key = match c.kind {
                ChangeKind::Added => "shaderpack.change.added",
                ChangeKind::Removed => "shaderpack.change.removed",
                ChangeKind::Replaced => "shaderpack.change.replaced",
                ChangeKind::Source => "shaderpack.change.source",
            };
            out.push(pair(key, &c.what));
        }
    }
    out.push(Block::Text(tr("shaderpack.consent.about"), Tone::Heading));
    out.push(pair("shaderpack.field.source", &pack.source));
    out.push(pair(
        "shaderpack.field.publisher",
        &publisher(&library.publisher),
    ));
    out.push(pair("shaderpack.field.pack_version", &pack.version));
    out.push(pair(
        "shaderpack.field.module_version",
        &library.module_version,
    ));
    out.push(pair("shaderpack.field.platform", &library.platform));
    out.push(pair("shaderpack.field.interface", &library.interface));
    out.push(Block::Text(tr("shaderpack.consent.files"), Tone::Heading));
    for f in &library.files {
        let role = tr(match f.role {
            FileRole::Main => "shaderpack.role.main",
            FileRole::Dependency => "shaderpack.role.dependency",
        });
        out.push(Block::Text(
            tr_args("shaderpack.pair", &[("name", &role), ("value", &f.path)]),
            Tone::Heading,
        ));
        out.push(Block::Text(f.purpose.clone(), Tone::Normal));
        if !f.shared_with.is_empty() {
            let others = f.shared_with.join(&tr("shaderpack.list_sep"));
            out.push(pair("shaderpack.field.shared_with", &others));
        }
        if f.allowed {
            out.push(Block::Text(tr("shaderpack.file.allowed"), Tone::Muted));
        }
        out.push(pair("shaderpack.field.full_path", &f.full_path));
        let size = tr_args("shaderpack.bytes", &[("count", &f.size.to_string())]);
        out.push(pair("shaderpack.field.size", &size));
        out.push(pair("shaderpack.field.sha256", &f.sha256));
    }
    out.push(Block::Text(
        tr("shaderpack.consent.scope_note"),
        Tone::Muted,
    ));
    out
}
