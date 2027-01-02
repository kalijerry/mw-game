//! 切换参数或重建设备，记录实际运行的功能。仅首次激活读取玩家明确选择的模块。
use super::{
    fields, label,
    pack::{Pack, LIGHT},
    Device, Lighting, Reply, Result, Running,
};
use serde_json::{json, Value};
use std::collections::BTreeSet;

#[derive(Default, Clone)]
pub(super) struct Live {
    pub key: String,
    pub armed: BTreeSet<String>,
    pub profile: Value,
    pub flags: u32,
    pub output: [u32; 2],
    pub libraries: Vec<String>,
}

pub(in super::super) struct Context<'a> {
    pub device: &'a mut Device,
    pub window: u64,
    pub size: [u32; 2],
    pub flags: u32,
    pub mask: &'a [u8],
    pub reply: Option<Reply>,
    pub rebuilt: bool,
}
impl<'a> Context<'a> {
    pub fn new(
        device: &'a mut Device,
        window: u64,
        size: [u32; 2],
        flags: u32,
        mask: &'a [u8],
    ) -> Self {
        Self {
            device,
            window,
            size,
            flags,
            mask,
            reply: None,
            rebuilt: false,
        }
    }
    fn apply(&mut self, live: &mut Live, replace: bool) -> Result<()> {
        let reply = if replace {
            self.rebuilt = true;
            self.device
                .activate(self.window, self.size, self.flags, self.mask, &live.profile)?
        } else {
            self.device.tune(&live.profile)?
        };
        live.flags = reply.flags;
        self.reply = Some(reply);
        Ok(())
    }
}

impl Live {
    fn reset_device(&self, prev: &Self) -> bool {
        let a = &self.profile;
        let b = &prev.profile;
        let query = |p: &Value| p["ray"] == true && p["quality"].as_u64().is_some_and(|q| q >= 2);
        self.key != prev.key
            || query(a) != query(b)
            || [
                "advanced", "sr", "fg", "output", "hdr", "approval", "pack", "modules", "folder",
                "plans",
            ]
            .iter()
            .any(|&id| a[id] != b[id])
            || (a["sr"] == true && a["percent"] != b["percent"])
    }
}

impl Lighting {
    fn candidate(&self, p: &Pack, armed: BTreeSet<String>) -> Result<Live> {
        if let Some(e) = &p.problem {
            return Err(e.clone());
        }
        let values = &p.draft;
        let output = if self.masked {
            [0, 0]
        } else {
            fields::OUTPUTS[values["output"] as usize]
        };
        let mut data = if p.advanced {
            fields::encode(values, true)
        } else {
            json!({"exposure":(values["exposure"]+1) as f64/8.0,"color":values["saturation"] as f64/100.})
        };
        data["advanced"] = json!(p.advanced);
        data["scale"] = json!(100);
        data["output"] = json!(output);
        data["sr"] = json!(false);
        data["fg"] = json!(false);
        let mut modules = vec![];
        let mut libraries = vec![];
        let mut used = BTreeSet::new();
        for m in &p.modules {
            let wanted = |id: &str| values.get(id) == Some(&1) && armed.contains(id);
            if !m.required && !m.fields().iter().any(|id| wanted(id)) {
                continue;
            }
            let meta = m.check.as_ref().map_err(Clone::clone)?;
            if !self.trust.allows(p, m) {
                return Err(label("needs"));
            }
            if let Some(slot) = m.slot {
                modules.push(json!({"slot":slot,"manifest":m.manifest,"approval":meta["digest"]}));
                used.insert(m.fields()[0].to_owned());
            } else {
                if self.masked {
                    return Err(label("no_sr"));
                }
                if self.stereo && wanted("fg") {
                    return Err(label("no_fg"));
                }
                data["approval"] = meta["digest"].clone();
                for id in ["sr", "fg"] {
                    if wanted(id) {
                        data[id] = json!(true);
                        used.insert(id.to_owned());
                    }
                }
            }
            libraries.push(m.id().to_owned());
        }
        if !modules.is_empty() || p.raw.get("plans").is_some() {
            data["folder"] = json!(p.origin);
            data["pack"] = p.raw.clone();
            data["plans"] = p.raw.get("plans").cloned().unwrap_or(json!({}));
            data["modules"] = json!(modules);
        }
        Ok(Live {
            key: p.key.clone(),
            armed: used,
            profile: data,
            flags: 0,
            output,
            libraries,
        })
    }

    pub(super) fn install(
        &mut self,
        ctx: &mut Context,
        mut fresh: Live,
        force: bool,
    ) -> Result<()> {
        let replace = force || fresh.reset_device(&self.live);
        if replace {
            ctx.rebuilt = true;
            ctx.device.close()?;
            self.running = None;
            if !fresh.libraries.is_empty() {
                self.running = Some(Running::start(
                    &self.trust.root,
                    &json!({
                        "pack":fresh.key,"modules":fresh.libraries.join(", ")
                    }),
                )?);
            }
        }
        ctx.apply(&mut fresh, replace)?;
        for (id, bit) in [("sr", 64), ("fg", 128)] {
            if fresh.flags & bit == 0 && fresh.armed.remove(id) {
                fresh.profile[id] = json!(false);
                self.message = label(if bit == 64 { "sr_failed" } else { "fg_failed" });
            }
        }
        if fresh.armed.is_empty() {
            self.running = None;
            fresh.libraries.clear();
            if let Some(obj) = fresh.profile.as_object_mut() {
                obj.remove("approval");
            }
        }
        self.live = fresh;
        Ok(())
    }

    /// 只有主动切图失败才可退回仍获准的上一个版本。撤销必须关闭相关实例。
    pub(super) fn activate(
        &mut self,
        ctx: &mut Context,
        key: &str,
        arm: BTreeSet<String>,
        rollback: bool,
    ) -> Result<()> {
        let candidate = self
            .packs
            .get(key)
            .ok_or_else(|| label("missing"))
            .and_then(|p| self.candidate(p, arm));
        let result = candidate.and_then(|c| self.install(ctx, c, false));
        let Err(e) = result else { return Ok(()) };
        if rollback && !self.live.key.is_empty() {
            if !ctx.rebuilt && (self.running.is_some() || self.live.libraries.is_empty()) {
                return Err(e);
            }
            let old = self.live.clone();
            if self.install(ctx, old, true).is_ok() {
                return Err(e);
            }
        }
        let basic = self.candidate(&self.packs[LIGHT], BTreeSet::new())?;
        if let Err(fallback) = self.install(ctx, basic, true) {
            self.live = Live::default();
            return Err(format!("{e} · {fallback}"));
        }
        Err(e)
    }

    pub(super) fn reconcile(&mut self, ctx: &mut Context) -> Result<()> {
        let key = self.live.key.clone();
        let Some(p) = self.packs.get(&key) else {
            return self.activate(ctx, LIGHT, BTreeSet::new(), false);
        };
        let mut arm = self.live.armed.clone();
        for m in &p.modules {
            if self.trust.allows(p, m) {
                continue;
            }
            for &field in m.fields() {
                arm.remove(field);
            }
        }
        if p.problem.is_some()
            || self
                .live
                .profile
                .get("pack")
                .is_some_and(|doc| *doc != p.raw)
            || p.modules
                .iter()
                .any(|m| m.required && !self.trust.allows(p, m))
        {
            return self.activate(ctx, LIGHT, BTreeSet::new(), false);
        }
        if arm != self.live.armed {
            self.activate(ctx, &key, arm, false)?;
        }
        Ok(())
    }
}
