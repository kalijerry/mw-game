//! 世界目录里的自定义层 `quests.json`：装载、游戏内改动、重载和整套导出。
//!
//! 改动先写盘再换书；写不下就整个不做。文件读不出来时仍开服，但拒绝游戏内改动，
//! 免得把写错了一处的手改文件整个盖掉。

use super::QuestHost;
use anyhow::{anyhow, ensure, Context, Result};
use mw_packs::quests::{edit_book, Book, Edit, Layer};
use std::path::{Path, PathBuf};

/// 世界自定义层文件。
const FILE: &str = "quests.json";
/// 整套导出的文件；改名成 [`FILE`] 就是导入。
const EXPORT: &str = "quests-export.json";

#[derive(Default)]
pub(super) struct Custom {
    /// 世界目录；还没合过书时为空。
    dir: Option<PathBuf>,
    layer: Layer,
    /// 文件在但读不出来的原因。
    broken: Option<String>,
}

fn read(dir: &Path) -> Result<Layer, String> {
    match std::fs::read_to_string(dir.join(FILE)) {
        Ok(text) => Layer::from_json(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Layer::default()),
        Err(e) => Err(e.to_string()),
    }
}

/// 先写临时文件再改名，断电不留半个文件。
fn write(path: &Path, layer: &Layer) -> Result<()> {
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, layer.to_json()).context("write quest file")?;
    std::fs::rename(&temp, path).context("replace quest file")
}

/// 书内容的指纹；零留给“界面手里还没有书”。
fn fingerprint(book: &Book) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(&book.to_layer())
        .unwrap_or_default()
        .hash(&mut hasher);
    hasher.finish().max(1)
}

impl QuestHost {
    /// 接上世界自定义层并合成整本书。文件写错时忽略它并说明，不挡开服。
    pub(in crate::authority) fn build(&mut self, world_dir: &Path) {
        self.custom.dir = Some(world_dir.to_owned());
        self.custom.broken = None;
        self.custom.layer = read(world_dir).unwrap_or_else(|e| {
            eprintln!("mw-network: {FILE} ignored: {e}");
            self.custom.broken = Some(e);
            Layer::default()
        });
        let defaults = self.load_defaults().unwrap_or_else(|e| {
            eprintln!("mw-network: quest defaults ignored: {e}");
            Vec::new()
        });
        let (book, problems) = Book::build(defaults.iter().chain([&self.custom.layer]));
        for problem in &problems {
            eprintln!("mw-network: quest book: {}: {}", problem.id, problem.what);
        }
        self.publish(book);
    }

    fn publish(&mut self, book: Book) {
        self.revision = fingerprint(&book);
        self.made.watch(&book);
        self.book = book;
    }

    fn dir(&self) -> Result<&Path> {
        self.custom.dir.as_deref().context("quest book not loaded")
    }

    /// 做一次游戏内改动并落盘。
    pub(super) fn edit(&mut self, edit: &Edit) -> Result<()> {
        if let Some(why) = &self.custom.broken {
            return Err(anyhow!("fix {FILE} and reload before editing: {why}"));
        }
        let defaults = self.load_defaults()?;
        let (layer, book) = edit_book(&defaults, &self.custom.layer, edit)
            .map_err(|p| anyhow!("quest edit refused: {}: {}", p.id, p.what))?;
        write(&self.dir()?.join(FILE), &layer)?;
        self.custom.layer = layer;
        self.publish(book);
        Ok(())
    }

    /// 手改了文件后重读；读不出来时保留现在这本。
    pub(in crate::authority) fn reload(&mut self) -> Result<()> {
        let dir = self.dir()?.to_owned();
        if let Err(e) = read(&dir) {
            return Err(anyhow!("{FILE}: {e}"));
        }
        self.build(&dir);
        Ok(())
    }

    /// 把现在整本书写成一个文件，返回文件名。导出的文件单独就能重现这本书。
    pub(in crate::authority) fn export(&self) -> Result<&'static str> {
        ensure!(self.revision != 0, "quest book not loaded");
        let mut layer = self.book.to_layer();
        layer.drop_defaults = true;
        write(&self.dir()?.join(EXPORT), &layer)?;
        Ok(EXPORT)
    }
}
