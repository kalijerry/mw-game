//! 菜单发起的显式操作。导入、扫描和重置不会把未运行的扩展加入调度。
use super::{
    fields, label,
    pack::{Pack, LIGHT},
    AfterGrant, Context, Lighting, PackIntent, Result,
};
use mw_ui::shader_packs::ConfigAction;
use serde_json::json;
use std::collections::BTreeSet;

impl Lighting {
    fn pack(&self, key: &str) -> Result<&Pack> {
        self.packs.get(key).ok_or_else(|| label("missing"))
    }

    fn refresh(&mut self, ctx: &mut Context) -> Result<()> {
        self.rescan(ctx.device);
        self.reconcile(ctx)
    }

    fn recheck(&mut self, ctx: &mut Context, key: &str) -> Result<()> {
        let p = self.pack(key)?;
        let raw = p.raw.clone();
        let source = p.origin.clone();
        self.refresh(ctx)?;
        let p = self.pack(key)?;
        if p.raw != raw || p.origin != source || p.problem.is_some() {
            return Err(label("changed"));
        }
        Ok(())
    }

    fn request(&mut self, ctx: &mut Context, key: &str, action: AfterGrant) -> Result<()> {
        let p = self.pack(key)?;
        let switching = matches!(action, AfterGrant::Use);
        let mut arm = if switching {
            BTreeSet::new()
        } else {
            self.live.armed.clone()
        };
        for m in &p.modules {
            let Some(&id) = m.fields().iter().find(|&&id| match &action {
                AfterGrant::Use => p.draft[id] != 0 || m.required,
                AfterGrant::Set { field, tick } => id == field && *tick != 0,
            }) else {
                continue;
            };
            if let Err(reason) = &m.check {
                return Err(reason.clone());
            }
            if !self.trust.allows(p, m) {
                self.review = Some((key.into(), m.id().into(), action));
                return Ok(());
            }
            if switching {
                for &field in m.fields() {
                    if p.draft[field] != 0 || m.required {
                        arm.insert(field.into());
                    }
                }
            } else {
                arm.insert(id.into());
            }
        }
        match action {
            AfterGrant::Set { field, tick } => self.adjust(ctx, key, field, tick, arm),
            AfterGrant::Use => {
                self.activate(ctx, key, arm, true)?;
                self.packs.get_mut(key).unwrap().pending = false;
                self.recovery = None;
                self.selected = key.to_owned();
                let mut data = self.prefs.data.clone();
                data["selected"] = json!(key);
                self.prefs.save(data)?;
                if self.message.is_empty() {
                    self.message = label("switched");
                }
                Ok(())
            }
        }
    }

    fn adjust(
        &mut self,
        ctx: &mut Context,
        key: &str,
        field: String,
        tick: u16,
        arm: BTreeSet<String>,
    ) -> Result<()> {
        let p = self.pack(key)?;
        let mut next = p.draft.clone();
        if field.starts_with("palette") {
            if tick > 1
                || !p
                    .modules
                    .iter()
                    .any(|m| !m.required && m.fields().contains(&field.as_str()))
            {
                return Err(label("invalid"));
            }
            next.insert(field, tick);
        } else {
            fields::set(&mut next, &field, tick)?;
        }
        self.preview(ctx, key, next, arm)
    }

    pub(super) fn preview(
        &mut self,
        ctx: &mut Context,
        key: &str,
        next: fields::Values,
        arm: BTreeSet<String>,
    ) -> Result<()> {
        let p = self.packs.get_mut(key).ok_or_else(|| label("missing"))?;
        let old = std::mem::replace(&mut p.draft, next);
        if self.live.key == key && !p.pending {
            if let Err(e) = self.activate(ctx, key, arm, true) {
                self.packs.get_mut(key).unwrap().draft = old;
                return Err(e);
            }
        }
        Ok(())
    }

    fn config(&mut self, ctx: &mut Context, key: &str, action: ConfigAction) -> Result<()> {
        use ConfigAction::*;
        if matches!(action, Guide | Example | Export | Import) {
            return self.tools(ctx, key, action);
        }
        let p = self.pack(key)?;
        let next = match action {
            Save => {
                let mut data = self.prefs.data.clone();
                data["profiles"][key] = p.encode(&p.draft);
                self.prefs.save(data)?;
                let p = self.packs.get_mut(key).unwrap();
                p.saved = p.draft.clone();
                self.message = label("saved");
                return Ok(());
            }
            Reset => p.defaults.clone(),
            Undo => p.saved.clone(),
            Set { field, tick } => {
                if self.live.key == key
                    && !p.pending
                    && tick == 1
                    && p.modules
                        .iter()
                        .any(|m| m.fields().contains(&field.as_str()))
                {
                    self.recheck(ctx, key)?;
                    return self.request(ctx, key, AfterGrant::Set { field, tick });
                }
                return self.adjust(ctx, key, field, tick, self.live.armed.clone());
            }
            _ => return Err(label("invalid")),
        };
        let was_pending = p.pending;
        self.packs.get_mut(key).unwrap().pending = false;
        let result = self.preview(ctx, key, next, self.live.armed.clone());
        if result.is_err() {
            self.packs.get_mut(key).unwrap().pending = was_pending;
        }
        result
    }

    fn revoke(
        &mut self,
        ctx: &mut Context,
        key: Option<&str>,
        file: Option<&str>,
        deny: bool,
    ) -> Result<()> {
        let result = self.trust.revoke(key, file, deny);
        for p in self
            .packs
            .values_mut()
            .filter(|p| key.is_none_or(|k| p.key == k))
        {
            for m in &p.modules {
                if m.required || self.trust.allows(p, m) {
                    continue;
                }
                for &id in m.fields() {
                    p.draft.insert(id.to_owned(), 0);
                }
            }
        }
        self.reconcile(ctx)?;
        result?;
        self.message = label(if deny { "refused" } else { "revoked" });
        Ok(())
    }

    pub(super) fn action(&mut self, ctx: &mut Context, action: PackIntent) -> Result<()> {
        use PackIntent::*;
        match action {
            Add => self.add(ctx),
            Refresh | Recheck(_) => self.refresh(ctx),
            Locate(key) => self.locate(ctx, &key),
            Unregister(key) => {
                if self.pack(&key)?.origin.is_none() {
                    return Err(label("invalid"));
                }
                self.revoke(ctx, Some(&key), None, false)?;
                if self.live.key == key {
                    self.activate(ctx, LIGHT, BTreeSet::new(), false)?;
                }
                if self.selected == key {
                    self.selected = self.live.key.clone();
                }
                let mut data = self.prefs.data.clone();
                data["sources"].as_object_mut().unwrap().remove(&key);
                data["profiles"].as_object_mut().unwrap().remove(&key);
                data["selected"] = json!(self.selected);
                self.prefs.save(data)?;
                self.packs.remove(&key);
                self.focus = Some(self.live.key.clone());
                self.message = label("removed");
                Ok(())
            }
            Configure { pack, action } => self.config(ctx, &pack, action),
            Use(key) => {
                self.recheck(ctx, &key)?;
                self.request(ctx, &key, AfterGrant::Use)
            }
            Grant {
                pack,
                library,
                digest,
                scope,
                after,
            } => {
                self.recheck(ctx, &pack)?;
                let p = &self.packs[&pack];
                let m = p
                    .modules
                    .iter()
                    .find(|m| m.id() == library)
                    .ok_or_else(|| label("changed"))?;
                self.trust.grant(p, m, &digest, scope)?;
                if let Some(next) = after {
                    self.request(ctx, &pack, next)?
                } else {
                    self.message = label("granted");
                }
                Ok(())
            }
            Deny {
                pack,
                library,
                use_basic,
            } => {
                self.revoke(ctx, Some(&pack), Some(&library), true)?;
                if use_basic
                    && !self
                        .pack(&pack)?
                        .modules
                        .iter()
                        .any(|m| m.required && m.id() == library)
                {
                    self.recheck(ctx, &pack)?;
                    self.request(ctx, &pack, AfterGrant::Use)?;
                }
                Ok(())
            }
            Revoke { pack, file } => self.revoke(ctx, Some(&pack), file.as_deref(), false),
            RevokeAll => self.revoke(ctx, None, None, false),
        }
    }
}
