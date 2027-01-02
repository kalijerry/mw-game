//! 向菜单提供只读快照。区分偏好、已授权文件和实际启用的图。
use super::{
    fields, label,
    pack::{Pack, LIGHT},
    EditorUpdate, Lighting,
};
use mw_ui::shader_packs::*;

impl Lighting {
    fn status(&self, p: &Pack) -> PackStatus {
        if p.problem.is_some() {
            return if p
                .origin
                .as_ref()
                .is_some_and(|o| !o.join("lighting.json").is_file())
            {
                PackStatus::Missing
            } else {
                PackStatus::Incompatible
            };
        }
        if self.recovery.is_some() && p.key == self.selected {
            return PackStatus::LastStartFailed;
        }
        for m in &p.modules {
            if m.required && m.check.is_err() {
                return PackStatus::Incompatible;
            }
            if m.required && !self.trust.allows(p, m) {
                return PackStatus::NeedsConsent;
            }
        }
        if p.pending {
            return PackStatus::UpdatePending;
        }
        if self.live.key == p.key {
            if p.modules.iter().any(|m| {
                m.fields()
                    .iter()
                    .any(|&id| p.draft[id] != 0 && !self.live.armed.contains(id))
            }) {
                PackStatus::BasicOnly
            } else {
                PackStatus::InUse
            }
        } else {
            PackStatus::Ready
        }
    }
    fn groups(&self, p: &Pack) -> Vec<ParameterGroup> {
        let selected = self.live.key == p.key;
        let sr = p
            .modules
            .iter()
            .any(|m| m.slot.is_none() && m.check.is_ok())
            && !self.masked;
        let limits = fields::Limits {
            sr,
            fg: sr && !self.stereo,
            active: self.live.flags,
            selected,
        };
        let mut groups = fields::groups(&p.draft, &limits);
        if !p.advanced {
            let mut controls: Vec<_> = groups
                .into_iter()
                .flat_map(|g| g.fields)
                .filter(|f| matches!(f.id.as_str(), "exposure" | "saturation" | "output"))
                .collect();
            for f in &mut controls {
                if f.id != "output" {
                    f.label = label(&format!("base_{}", f.id));
                }
            }
            for m in &p.modules {
                let id = m.fields()[0];
                let tick = p.draft[id];
                controls.push(Parameter {
                    id: id.into(),
                    label: label(id),
                    display: label(if tick == 1 { "on" } else { "off" }),
                    tick,
                    last: 1,
                    choices: vec![],
                    toggle: true,
                    enabled: !m.required && m.check.is_ok(),
                    hint: if m.required {
                        label("required")
                    } else {
                        String::new()
                    },
                });
            }
            groups = vec![ParameterGroup {
                label: label("base"),
                fields: controls,
            }];
        }
        if self.masked {
            for f in groups
                .iter_mut()
                .flat_map(|g| &mut g.fields)
                .filter(|f| f.id == "output")
            {
                f.enabled = false;
                f.hint = label("mask");
            }
        }
        groups
    }
    fn row(&self, p: &Pack, window: [u32; 2]) -> PackRow {
        let mut libraries = vec![];
        for (i, m) in p.modules.iter().enumerate() {
            if !p.modules[..i].iter().any(|o| o.id() == m.id()) {
                libraries.push(self.library(p, m))
            }
        }
        let mut diagnostics = vec![p.source()];
        let mut effects = vec![];
        let status = self.status(p);
        if let Some(reason) = &p.problem {
            diagnostics.push(reason.clone());
        }
        if !p.notice.is_empty() {
            diagnostics.push(p.notice.clone());
        }
        if self.live.key == p.key {
            let flags = self.live.flags;
            let [w, h] = self.output(window);
            let w = if self.stereo { w / 2 } else { w };
            let fraction = if flags & 64 != 0 {
                self.live.profile["percent"].as_u64().unwrap_or(100) as u32
            } else {
                100
            };
            let size = format!(
                "{}×{} → {w}×{h}",
                (w * fraction + 50) / 100,
                (h * fraction + 50) / 100
            );
            effects.push(Effect {
                name: label(if self.stereo { "eye" } else { "actual" }),
                state: size,
            });
            for (id, bit) in [("sr", 64), ("fg", 128), ("hdr", 256), ("ray", 512)] {
                if p.advanced {
                    effects.push(Effect {
                        name: label(id),
                        state: label(if flags & bit != 0 { "on" } else { "off" }),
                    });
                }
            }
            if status == PackStatus::BasicOnly {
                diagnostics.push(label("manual"));
            }
            diagnostics.extend(effects.iter().map(|e| format!("{} · {}", e.name, e.state)));
        }
        for lib in &libraries {
            if let Some(reason) = &lib.blocked {
                diagnostics.push(reason.clone());
            }
        }
        if self.trust.developer {
            diagnostics.push(label("developer"))
        }
        PackRow {
            key: p.key.clone(),
            name: p.name(),
            version: p.version.clone(),
            source: p.source(),
            status,
            builtin: p.origin.is_none(),
            effects,
            libraries,
            diagnostics,
        }
    }

    pub(super) fn snapshot(&mut self, window: [u32; 2]) -> EditorUpdate {
        let mut packs: Vec<_> = self.packs.values().map(|p| self.row(p, window)).collect();
        packs.sort_by_key(|p| (!p.builtin, p.key == LIGHT));
        let basic_only = packs
            .iter()
            .any(|p| p.key == self.live.key && p.status == PackStatus::BasicOnly);
        let forms = self
            .packs
            .values()
            .filter(|p| p.problem.is_none())
            .map(|p| {
                (
                    p.key.clone(),
                    PackForm {
                        dirty: p.saved != p.draft,
                        groups: self.groups(p),
                        session_only: self.trust.developer,
                    },
                )
            })
            .collect();
        let mut message = std::mem::take(&mut self.message);
        if message.is_empty() {
            if let Some(names) = &self.recovery {
                message = format!("{} · {names}", label("recovery"));
            } else if basic_only {
                message = label("manual");
            }
        }
        EditorUpdate {
            view: ShaderPackView {
                backend: label("backend"),
                import: Availability::Ready,
                packs,
                basic_only,
                in_use: Some(self.live.key.clone()),
            },
            selected: self.selected.clone(),
            forms,
            message,
            focus: self.focus.take(),
            review: self.review.take(),
        }
    }
}
