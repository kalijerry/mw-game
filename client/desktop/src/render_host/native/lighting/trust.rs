//! 按文件核对本机决定。主库和依赖一起询问，依赖在同一来源内共享。
use super::{
    label,
    pack::{Catalog, Module, Pack},
    store, Result,
};
use mw_ui::shader_packs::{Change, ChangeKind, GrantScope, GrantState};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

pub(super) struct Trust {
    pub root: PathBuf,
    pub problem: Option<String>,
    pub developer: bool,
    disk: Value,
    session: Value,
    denied: BTreeSet<(String, String)>,
    pub changes: BTreeMap<String, Vec<Change>>,
}

fn identity(p: &Pack, path: &str) -> Option<Value> {
    let mut manifests = BTreeSet::new();
    let mut found = None;
    for m in &p.modules {
        let Ok(meta) = &m.check else { continue };
        for file in meta["files"].as_array()? {
            if file["path"] != path {
                continue;
            }
            if found.is_some_and(|v| v != file) {
                return None;
            }
            found = Some(file);
            manifests.insert(meta["manifest"].as_str()?);
        }
    }
    let file = found?;
    Some(
        json!({"source":p.origin,"id":p.key,"version":p.version,"abi":1,
        "manifests":manifests,"file":file}),
    )
}
fn remove(data: &mut Value, key: &str, id: Option<&str>) {
    if let Some(id) = id {
        if let Some(files) = data[key].as_object_mut() {
            files.remove(id);
        }
    } else if let Some(entries) = data.as_object_mut() {
        entries.remove(key);
    }
}
impl Trust {
    pub fn load(root: PathBuf, developer: bool) -> Self {
        let path = root.join("grants-v1.json");
        let mut problem = None;
        let disk = if !root.is_absolute() {
            problem = Some(label("no_store"));
            json!({})
        } else if path.exists() {
            match store::read(&path) {
                Ok(v) if v.is_object() => v,
                _ => {
                    problem = Some(label("bad_store"));
                    json!({})
                }
            }
        } else {
            json!({})
        };
        Self {
            root,
            problem,
            developer,
            disk,
            session: json!({}),
            denied: BTreeSet::new(),
            changes: BTreeMap::new(),
        }
    }

    fn persist(&mut self, data: Value) -> Result<()> {
        if !self.root.is_absolute() {
            return Err(label("no_store"));
        }
        let path = self.root.join("grants-v1.json");
        if let Err(e) = store::write(&path, &data) {
            self.problem = Some(e.clone());
            return Err(e);
        }
        self.problem = None;
        self.disk = data;
        Ok(())
    }

    pub fn prune(&mut self, packs: &Catalog) -> Result<()> {
        let current = Self::load(self.root.clone(), self.developer);
        self.problem = current.problem;
        self.disk = current.disk;
        if let Some(error) = &self.problem {
            return Err(error.clone());
        }
        let mut next = self.disk.clone();
        for data in [&mut next, &mut self.session] {
            let Some(map) = data.as_object_mut() else {
                continue;
            };
            map.retain(|key, entries| {
                if !packs.contains_key(key) {
                    return true;
                }
                let Some(files) = entries.as_object_mut() else {
                    return false;
                };
                files.retain(|path, record| {
                    let now = packs.get(key).and_then(|p| identity(p, path));
                    if now.as_ref() == Some(record) {
                        return true;
                    }
                    let kind = match now {
                        None => ChangeKind::Removed,
                        Some(v) if v["source"] != record["source"] => ChangeKind::Source,
                        _ => ChangeKind::Replaced,
                    };
                    self.changes.entry(key.clone()).or_default().push(Change {
                        kind,
                        what: path.clone(),
                    });
                    false
                });
                !files.is_empty()
            });
        }
        if self.disk != next {
            self.persist(next)?;
        }
        Ok(())
    }

    pub fn file(&self, p: &Pack, id: &str) -> GrantState {
        if self.problem.is_some() {
            return GrantState::NotAsked;
        }
        let Some(file) = identity(p, id) else {
            return GrantState::NotAsked;
        };
        if !self.developer && self.disk[&p.key][id] == file {
            GrantState::Remembered
        } else if self.session[&p.key][id] == file {
            GrantState::Session
        } else {
            GrantState::NotAsked
        }
    }
    pub fn state(&self, p: &Pack, m: &Module) -> GrantState {
        if self.denied.contains(&(p.key.clone(), m.id().into())) {
            return GrantState::Denied;
        }
        let Ok(meta) = &m.check else {
            return GrantState::NotAsked;
        };
        let mut scope = GrantState::Remembered;
        for file in meta["files"].as_array().into_iter().flatten() {
            match self.file(p, file["path"].as_str().unwrap_or("")) {
                GrantState::Remembered => {}
                GrantState::Session => scope = GrantState::Session,
                _ => return GrantState::NotAsked,
            }
        }
        scope
    }
    pub fn allows(&self, p: &Pack, m: &Module) -> bool {
        matches!(
            self.state(p, m),
            GrantState::Session | GrantState::Remembered
        )
    }
    pub fn grant(&mut self, p: &Pack, m: &Module, digest: &str, scope: GrantScope) -> Result<()> {
        if let Some(e) = &self.problem {
            return Err(e.clone());
        }
        let meta = m.check.as_ref().map_err(Clone::clone)?;
        if meta["digest"] != digest || self.developer && scope == GrantScope::Remember {
            return Err(label("changed"));
        }
        let mut next = if scope == GrantScope::Remember {
            self.disk.clone()
        } else {
            self.session.clone()
        };
        for file in meta["files"].as_array().ok_or_else(|| label("invalid"))? {
            let id = file["path"].as_str().ok_or_else(|| label("invalid"))?;
            next[&p.key][id] = identity(p, id).ok_or_else(|| label("changed"))?;
        }
        if scope == GrantScope::Remember {
            self.persist(next)?;
        } else {
            if !self.developer && self.disk[&p.key].get(m.id()).is_some() {
                // 改为仅本次时取消主库的长期许可，不影响其他主库共用的依赖。
                let mut disk = self.disk.clone();
                remove(&mut disk, &p.key, Some(m.id()));
                self.persist(disk)?;
            }
            self.session = next;
        }
        self.denied.remove(&(p.key.clone(), m.id().into()));
        self.changes.remove(&p.key);
        Ok(())
    }
    pub fn revoke(&mut self, pack: Option<&str>, file: Option<&str>, deny: bool) -> Result<()> {
        let current = Self::load(self.root.clone(), self.developer);
        self.disk = current.disk;
        self.problem = current.problem;
        let mut next = self.disk.clone();
        if let Some(key) = pack {
            remove(&mut next, key, file);
            remove(&mut self.session, key, file);
            if let Some(id) = file {
                if deny {
                    self.denied.insert((key.into(), id.into()));
                }
            } else {
                self.denied.retain(|(k, _)| k != key);
            }
        } else {
            next = json!({});
            self.session = json!({});
            self.denied.clear();
        }
        if next != self.disk || pack.is_none() {
            self.persist(next)?;
        }
        Ok(())
    }
}
