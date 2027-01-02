//! 系统目录选择和纯数据交换。导出地点始终为新子目录，绝不替换玩家文件。
use super::{
    label,
    pack::{Pack, LIGHT},
    store, Context, Lighting, Result,
};
use mw_ui::shader_packs::ConfigAction;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn choose(ctx: &mut Context, key: &str) -> Result<Option<PathBuf>> {
    let result = ctx
        .device
        .query(json!({"op":"folder","window":ctx.window,"title":label(key)}))?;
    Ok(result.as_str().filter(|s| !s.is_empty()).map(PathBuf::from))
}

fn copy_assets(from: &Path, to: &Path) -> Result<()> {
    let map = |e: std::io::Error| e.to_string();
    fs::create_dir_all(to).map_err(map)?;
    for item in fs::read_dir(from).map_err(map)? {
        let item = item.map_err(map)?;
        let file = item.path();
        if !item.file_type().map_err(map)?.is_file() || file.extension().is_none_or(|e| e != "spv")
        {
            continue;
        }
        let Some(key) = file.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()) {
            fs::copy(&file, to.join(item.file_name())).map_err(map)?;
        }
    }
    Ok(())
}

impl Lighting {
    fn register(&mut self, ctx: &mut Context, path: &Path, replace: Option<&str>) -> Result<()> {
        let p = Pack::open(ctx.device, path, self.advanced, self.sdk)?;
        if replace.is_some_and(|key| key != p.key) {
            return Err(label("other_id"));
        }
        if let Some(old) = self.packs.get(&p.key) {
            if old.origin.as_deref() != Some(path) {
                if old.problem.is_none() {
                    return Err(label("duplicate"));
                }
                self.trust.revoke(Some(&p.key), None, false)?;
            }
        } else if self.prefs.data["sources"].as_object().unwrap().len() >= 48 {
            return Err(label("limit"));
        }
        let mut data = self.prefs.data.clone();
        data["sources"][&p.key] = json!(path);
        self.prefs.save(data)?;
        self.focus = Some(p.key);
        self.rescan(ctx.device);
        self.reconcile(ctx)?;
        self.message = label("added");
        Ok(())
    }
    pub(super) fn add(&mut self, ctx: &mut Context) -> Result<()> {
        let Some(path) = choose(ctx, "add_folder")? else {
            return Ok(());
        };
        self.register(ctx, &path, None)
    }
    pub(super) fn locate(&mut self, ctx: &mut Context, key: &str) -> Result<()> {
        let Some(p) = self.packs.get(key) else {
            return Err(label("missing"));
        };
        if let Some(path) = &p.origin {
            if path.is_dir() {
                return crate::storage::open_folder(path);
            }
        }
        let Some(path) = choose(ctx, "find_folder")? else {
            return Ok(());
        };
        self.register(ctx, &path, Some(key))
    }
    fn export(&mut self, ctx: &mut Context, key: &str, example: bool) -> Result<()> {
        let Some(p) = self.packs.get(key) else {
            return Err(label("missing"));
        };
        let Some(parent) = choose(ctx, "destination")? else {
            return Ok(());
        };
        let name = if example {
            "lighting-example"
        } else {
            "lighting"
        };
        let path = store::folder(&parent, name)?;
        let id = path.file_name().unwrap().to_string_lossy();
        let mut settings = p.encode(if example { &p.defaults } else { &p.draft });
        // 调色端口只能在声明它的目录中运行，纯数据包不携带其启用状态。
        if let Some(values) = settings.as_object_mut() {
            values.remove("palette0");
            values.remove("palette1");
        }
        let mut doc = json!({
            "format":1, "id":id, "name":format!("{} · {id}",p.name().chars().take(24).collect::<String>()),
            "version":"1.0", "base":if p.advanced {"advanced"}else{"light"}, "settings":settings
        });
        if example {
            let plans = ctx
                .device
                .query(json!({"op":"plans","advanced":p.advanced}))?;
            for key in plans.as_object().ok_or_else(|| label("invalid"))?.keys() {
                let file = format!("{key}.ir.json");
                fs::copy(self.root.join(&file), path.join(&file)).map_err(|e| e.to_string())?;
            }
            doc["plans"] = plans;
            copy_assets(
                &self.root.join(".studio/renderer"),
                &path.join(".studio/renderer"),
            )?;
            fs::write(
                path.join("README.md"),
                include_str!("../../../../../native/author.md"),
            )
            .map_err(|e| e.to_string())?;
        }
        store::write(&path.join("lighting.json"), &doc)?;
        self.message = format!(
            "{} · {}",
            label(if example { "example_ok" } else { "exported" }),
            path.display()
        );
        Ok(())
    }

    pub(super) fn tools(
        &mut self,
        ctx: &mut Context,
        key: &str,
        action: ConfigAction,
    ) -> Result<()> {
        use ConfigAction::*;
        match action {
            Guide => {
                let guide = self.root.join("author");
                let dev = Path::new(env!("CARGO_MANIFEST_DIR")).join("../native");
                if guide.is_dir() {
                    crate::storage::open_folder(&guide)
                } else if dev.is_dir() {
                    crate::storage::open_folder(&dev)
                } else {
                    Err(label("no_guide"))
                }
            }
            Export => self.export(ctx, key, false),
            Example => self.export(
                ctx,
                if self.packs.get(key).is_some_and(|p| p.problem.is_none()) {
                    key
                } else {
                    LIGHT
                },
                true,
            ),
            Import => {
                let Some(path) = choose(ctx, "import_folder")? else {
                    return Ok(());
                };
                let doc = ctx.device.query(json!({"op":"pack","root":path}))?;
                let p = self.packs.get(key).ok_or_else(|| label("missing"))?;
                if doc["format"] != 1
                    || doc["base"] != if p.advanced { "advanced" } else { "light" }
                {
                    return Err(label("incompatible"));
                }
                let v = p.parse(doc.get("settings").unwrap_or(&Value::Null))?;
                // 导入只更新草稿。即使当前正在使用同一个包也不重建或执行模块。
                let p = self.packs.get_mut(key).unwrap();
                p.draft = v;
                p.pending = true;
                self.message = label("imported");
                Ok(())
            }
            _ => Err(label("invalid")),
        }
    }
}
