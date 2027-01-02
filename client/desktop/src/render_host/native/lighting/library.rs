//! 按主库合并用途，保留各个依赖自己的签名与授权状态。
use super::{
    label,
    pack::{Module, Pack},
    Lighting,
};
use mw_ui::shader_packs::*;
use serde_json::Value;

fn publisher(info: &Value) -> Publisher {
    match info["state"].as_str() {
        Some("verified") => Publisher::Verified(info["name"].as_str().unwrap_or_default().into()),
        Some("unverified") => Publisher::Unverified(label("unknown")),
        Some("unsigned") => Publisher::Unsigned,
        _ => Publisher::Invalid,
    }
}

fn purpose(f: &Value, main: bool) -> String {
    let mut use_name = label(if main { "main" } else { "dependency" });
    let signature = match publisher(&f["publisher"]) {
        Publisher::Verified(name) => format!("{} · {name}", label("verified")),
        Publisher::Unsigned => mw_ui::i18n::tr("shaderpack.publisher.unsigned"),
        _ => label("unknown"),
    };
    use_name.push_str(&format!(" · {signature}"));
    use_name
}

impl Lighting {
    pub(super) fn library(&self, p: &Pack, m: &Module) -> NativeLibrary {
        let info = m.check.as_ref().unwrap_or(&Value::Null);
        let mut files = vec![];
        for (index, f) in info["files"].as_array().into_iter().flatten().enumerate() {
            let path = f["path"].as_str().unwrap_or_default();
            let shared_with = p
                .modules
                .iter()
                .filter(|other| {
                    other.id() != m.id()
                        && other.check.as_ref().is_ok_and(|v| {
                            v["files"]
                                .as_array()
                                .is_some_and(|a| a.iter().any(|f| f["path"] == path))
                        })
                })
                .map(|o| o.id().to_owned())
                .collect();
            files.push(NativeFile {
                role: if index == 0 {
                    FileRole::Main
                } else {
                    FileRole::Dependency
                },
                path: path.into(),
                full_path: f["full"].as_str().unwrap_or_default().into(),
                size: f["size"].as_u64().unwrap_or(0),
                sha256: f["sha256"].as_str().unwrap_or_default().into(),
                purpose: purpose(f, index == 0),
                shared_with,
                allowed: matches!(
                    self.trust.file(p, path),
                    GrantState::Session | GrantState::Remembered
                ),
            });
        }
        if files.is_empty() {
            files.push(NativeFile {
                role: FileRole::Main,
                path: m.manifest.clone(),
                full_path: p.source(),
                size: 0,
                sha256: "—".into(),
                purpose: label("pending"),
                shared_with: vec![],
                allowed: false,
            });
        }
        let uses = p
            .modules
            .iter()
            .filter(|other| other.id() == m.id())
            .flat_map(|m| {
                m.fields().iter().map(|id| LibraryUse {
                    name: label(id),
                    required: m.required,
                })
            })
            .collect();
        let blocked = m
            .check
            .as_ref()
            .err()
            .cloned()
            .or_else(|| self.trust.problem.clone());
        NativeLibrary {
            files,
            uses,
            grant: self.trust.state(p, m),
            platform: "Windows x64".into(),
            interface: "ABI 1 · v1".into(),
            module_version: info["version"].as_str().unwrap_or("—").into(),
            publisher: if info.is_null() {
                Publisher::Unverified(label("unknown"))
            } else {
                publisher(&info["files"][0]["publisher"])
            },
            digest: info["digest"].as_str().unwrap_or_default().into(),
            blocked,
            changes: self.trust.changes.get(&p.key).cloned().unwrap_or_default(),
        }
    }
}
