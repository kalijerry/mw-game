//! 本机后端的光影包目录、运行快照和菜单入口。离线走查不接玩家授权库。
mod action;
mod fields;
mod files;
mod library;
mod pack;
mod runtime;
mod store;
mod trust;
mod view;

use super::abi::{Device, Reply};
use mw_ui::{
    i18n::tr,
    shader_packs::{AfterGrant, EditorUpdate, PackIntent},
};
use pack::{Catalog, Pack, ADVANCED, LIGHT};
pub(super) use runtime::Context;
use runtime::Live;
use serde_json::{json, Value};
use std::{collections::BTreeSet, path::PathBuf};
use store::{Preferences, Running};
use trust::Trust;

type Result<T> = std::result::Result<T, String>;
fn label(key: &str) -> String {
    tr(&format!("shaderpack.config.{}", key.to_ascii_lowercase()))
}

pub(super) struct Lighting {
    root: PathBuf,
    advanced: bool,
    sdk: bool,
    stereo: bool,
    masked: bool,
    packs: Catalog,
    trust: Trust,
    prefs: Preferences,
    selected: String,
    live: Live,
    running: Option<Running>,
    recovery: Option<String>,
    message: String,
    focus: Option<String>,
    review: Option<(String, String, AfterGrant)>,
}

impl Lighting {
    pub(super) fn start(
        window: u64,
        size: [u32; 2],
        flags: u32,
        mask: &[u8],
    ) -> Result<(Device, Reply, Self)> {
        let mut device = Device::bind()?;
        let info = device.query(json!({"op":"features"}))?;
        let user =
            PathBuf::from(info["local"].as_str().unwrap_or_default()).join("mw-game/lighting");
        let prefs = Preferences::load();
        let mut ctx = Context::new(&mut device, window, size, flags, mask);
        let mut library = Self::new(&mut ctx, info, user, prefs)?;
        let reply = ctx.reply.ok_or_else(|| label("incompatible"))?;
        library.live.flags = reply.flags;
        Ok((device, reply, library))
    }

    fn new(
        ctx: &mut Context,
        info: Value,
        user: PathBuf,
        (prefs, message): (Preferences, String),
    ) -> Result<Self> {
        let advanced = info["advanced"] == true;
        let sdk = info["reconstruction"] == true;
        let developer = std::env::var("MW_NATIVE_DEV").as_deref() == Ok("1");
        let selected = prefs.data["selected"]
            .as_str()
            .unwrap_or(if advanced { ADVANCED } else { LIGHT })
            .to_owned();
        let recovery = user
            .is_absolute()
            .then(|| Running::previous(&user))
            .flatten();
        let mut this = Self {
            root: PathBuf::from(info["root"].as_str().ok_or_else(|| label("invalid"))?),
            advanced,
            sdk,
            stereo: ctx.flags & 4 != 0,
            masked: !ctx.mask.is_empty(),
            packs: Catalog::new(),
            trust: Trust::load(user, developer),
            prefs,
            selected,
            live: Live::default(),
            running: None,
            recovery,
            message,
            focus: None,
            review: None,
        };
        this.rescan(ctx.device);
        if let Ok(options) = std::env::var("MW_NATIVE_PREVIEW") {
            let key = if advanced && std::env::var("MW_NATIVE_PACK").as_deref() == Ok("advanced") {
                ADVANCED
            } else {
                LIGHT
            };
            let p = this.packs.get_mut(key).unwrap();
            match serde_json::from_str(&options)
                .map_err(|e| e.to_string())
                .and_then(|v| p.parse(&v))
            {
                Ok(draft) => {
                    p.draft = draft;
                    this.selected = key.into();
                }
                Err(e) => this.message = e,
            }
        }
        let name = this.selected.clone();
        let basic = this.recovery.is_some()
            || this
                .packs
                .get(&name)
                .is_none_or(|p| p.problem.is_some() || p.modules.iter().any(|m| m.required));
        let initial = if basic { LIGHT } else { &name };
        if let Err(e) = this.activate(ctx, initial, BTreeSet::new(), false) {
            if this.live.key.is_empty() {
                return Err(e);
            }
            this.message = e;
        }
        Ok(this)
    }

    fn rescan(&mut self, device: &mut Device) {
        let mut packs = Catalog::new();
        for high in [false, true] {
            if high && !self.advanced {
                continue;
            }
            let p = Pack::builtin(high, self.sdk);
            packs.insert(p.key.clone(), p);
        }
        if let Some(sources) = self.prefs.data["sources"].as_object() {
            for (key, src) in sources.iter().take(48) {
                let Some(path) = src.as_str().map(PathBuf::from) else {
                    continue;
                };
                if !key.starts_with("local:") || !path.is_absolute() {
                    continue;
                }
                let pack = match Pack::open(device, &path, self.advanced, self.sdk) {
                    Ok(p) if p.key == *key => p,
                    Ok(_) => Pack::broken(key, &path, label("changed")),
                    Err(e) => Pack::broken(key, &path, e),
                };
                packs.insert(key.clone(), pack);
            }
        }
        let mut sdk = None;
        for p in packs.values_mut().filter(|p| p.problem.is_none()) {
            if p.advanced && !p.modules.is_empty() {
                p.modules[0].check = sdk
                    .get_or_insert_with(|| device.query(json!({"op":"reconstruction"})))
                    .clone();
            } else {
                p.inspect(device);
            }
            p.restore(&self.prefs.data["profiles"]);
            if let Some(old) = self.packs.get(&p.key) {
                if p.raw == old.raw && p.origin == old.origin && old.problem.is_none() {
                    p.draft = old.draft.clone();
                    p.pending = old.pending;
                }
            }
        }
        self.packs = packs;
        if let Err(e) = self.trust.prune(&self.packs) {
            self.message = e;
        }
    }

    pub(super) fn resume(
        &mut self,
        device: &mut Device,
        window: u64,
        size: [u32; 2],
        flags: u32,
        mask: &[u8],
    ) -> Result<Reply> {
        let mut ctx = Context::new(device, window, size, flags, mask);
        let old = self.live.clone();
        if let Err(e) = self.install(&mut ctx, old, true) {
            self.message = e;
            self.live = Live::default();
            self.activate(&mut ctx, LIGHT, BTreeSet::new(), false)?;
        }
        ctx.reply.ok_or_else(|| label("incompatible"))
    }
    pub(super) fn output(&self, window: [u32; 2]) -> [u32; 2] {
        if self.masked || self.live.output[0] == 0 {
            window
        } else {
            self.live.output
        }
    }
}

impl Lighting {
    pub(super) fn interact(
        &mut self,
        ctx: &mut Context,
        flags: u32,
        intent: Option<PackIntent>,
    ) -> EditorUpdate {
        self.live.flags = flags;
        if let Some(action) = intent {
            self.message.clear();
            if let Err(e) = self.action(ctx, action) {
                self.message = e;
            }
        }
        self.snapshot(ctx.size)
    }
}
