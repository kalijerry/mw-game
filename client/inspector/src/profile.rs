//! 打开的一份采样：解析出的热点、调用树，和选中函数的汇编。

use mw_symbols::{Flame, Hotspots, Location, Profile, SymbolDir};
use std::path::PathBuf;

/// 热点表的一行：函数、自身次数、总次数、位置。
pub type Row = (String, u64, u64, Option<Location>);

pub struct Sampled {
    hot: Hotspots,
    /// 符号文件和程序所在目录。
    pub folder: PathBuf,
    pub rows: Vec<Row>,
    pub flame: Flame,
    /// 选中的函数。
    pub picked: Option<String>,
    /// 选中函数的汇编文本，或做不出来的原因。
    pub asm: Result<String, String>,
}

impl Sampled {
    /// 先在调试器自己所在的目录里找符号。
    pub fn new(profile: Profile) -> Self {
        let beside = std::env::current_exe().ok();
        let folder = beside
            .and_then(|p| p.parent().map(PathBuf::from))
            .unwrap_or_default();
        Self::load(profile, folder)
    }

    fn load(profile: Profile, folder: PathBuf) -> Self {
        let hot = Hotspots::new(profile, &SymbolDir::new(&folder));
        let rows = hot.ranking();
        let flame = hot.flame();
        let first = rows.first().map(|r| r.0.clone());
        let mut sampled = Self {
            hot,
            folder,
            rows,
            flame,
            picked: None,
            asm: Ok(String::new()),
        };
        if let Some(name) = first {
            sampled.pick(name);
        }
        sampled
    }

    /// 换一个目录找符号和程序。
    pub fn use_folder(&mut self, folder: PathBuf) {
        *self = Self::load(self.hot.profile().clone(), folder);
    }

    pub fn pick(&mut self, name: String) {
        let dir = SymbolDir::new(&self.folder);
        // 目录是仓库根时顺带带出源码行。
        let source = self.folder.join("Cargo.toml").is_file();
        self.asm = self.hot.disassemble(
            &name,
            &dir,
            &self.folder,
            source.then_some(self.folder.as_path()),
            false,
        );
        self.picked = Some(name);
    }

    pub fn total(&self) -> u64 {
        self.hot.profile().total().max(1)
    }

    pub fn problems(&self) -> &[String] {
        &self.hot.problems
    }

    pub fn build(&self) -> &str {
        &self.hot.profile().build
    }
}
