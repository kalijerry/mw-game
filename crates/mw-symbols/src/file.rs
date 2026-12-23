//! 打开单个符号文件，按模块内偏移查源码位置。

use pdb_addr2line::pdb::PDB;
use std::fmt;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

/// 打开或查询符号失败的原因。
#[derive(Debug)]
pub enum Error {
    /// 文件读不了或格式不认识。
    Unreadable(PathBuf, String),
    /// 符号文件和出事的程序不是同一次编译出来的。
    Mismatch {
        /// 报告里记的构建编号。
        expected: String,
        /// 符号文件自己的构建编号。
        found: String,
    },
    /// 符号目录里没有这个模块的文件。
    Missing(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unreadable(path, why) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                write!(f, "符号文件 {name} 读不了：{why}")
            }
            Error::Mismatch { expected, found } => write!(
                f,
                "符号和程序的编号不一致（程序 {expected}，符号 {found}），请换成同一次构建的符号包"
            ),
            Error::Missing(name) => write!(f, "符号目录里没有 {name} 的符号"),
        }
    }
}

impl std::error::Error for Error {}

/// 一层源码位置。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Location {
    /// 函数名。
    pub function: Option<String>,
    /// 源码文件，是编译机上的路径。
    pub file: Option<String>,
    /// 行号。
    pub line: Option<u32>,
}

/// 一份打开的符号文件。
pub struct Symbols(Kind);

enum Kind {
    Pdb(PathBuf),
    Dwarf {
        loader: Box<addr2line::Loader>,
        base: u64,
    },
}

pub(crate) fn is_pdb(path: &Path) -> bool {
    File::open(path).is_ok_and(|f| PDB::open(BufReader::new(f)).is_ok())
}

/// 符号文件的构建编号，写法与 [`mw_stack::build_id`] 一致。
pub(crate) fn id_of(path: &Path) -> Option<String> {
    if !is_pdb(path) {
        return mw_stack::build_id(path);
    }
    let mut pdb = PDB::open(BufReader::new(File::open(path).ok()?)).ok()?;
    let guid = pdb.pdb_information().ok()?.guid;
    Some(format!("pdb:{}", guid.simple()))
}

impl Symbols {
    /// 打开 `path`；给出 `expected` 时先核对构建编号。
    pub fn open(path: &Path, expected: Option<&str>) -> Result<Self, Error> {
        let unreadable = |why: String| Error::Unreadable(path.to_owned(), why);
        if let Some(expected) = expected {
            let found = id_of(path).unwrap_or_else(|| "无".into());
            if found != expected {
                return Err(Error::Mismatch {
                    expected: expected.into(),
                    found,
                });
            }
        }
        if is_pdb(path) {
            return Ok(Symbols(Kind::Pdb(path.to_owned())));
        }
        let loader = addr2line::Loader::new(path).map_err(|e| unreadable(e.to_string()))?;
        let base = loader.relative_address_base();
        Ok(Symbols(Kind::Dwarf {
            loader: Box::new(loader),
            base,
        }))
    }

    /// 查一批模块内偏移，每个给出从最内层内联到所在函数的各层位置；查不到时是空表。
    pub fn resolve(&self, offsets: &[u64]) -> Result<Vec<Vec<Location>>, Error> {
        match &self.0 {
            Kind::Pdb(path) => resolve_pdb(path, offsets),
            Kind::Dwarf { loader, base } => Ok(offsets
                .iter()
                .map(|offset| resolve_dwarf(loader, base.wrapping_add(*offset)))
                .collect()),
        }
    }
}

fn resolve_dwarf(loader: &addr2line::Loader, address: u64) -> Vec<Location> {
    let mut out = Vec::new();
    if let Ok(mut frames) = loader.find_frames(address) {
        while let Ok(Some(frame)) = frames.next() {
            out.push(Location {
                function: frame
                    .function
                    .and_then(|f| f.demangle().ok().map(|n| n.into_owned())),
                file: frame.location.as_ref().and_then(|l| l.file.map(Into::into)),
                line: frame.location.and_then(|l| l.line),
            });
        }
    }
    if out.is_empty() {
        if let Some(name) = loader.find_symbol(address) {
            out.push(Location {
                function: Some(addr2line::demangle_auto(name.into(), None).into_owned()),
                file: None,
                line: None,
            });
        }
    }
    out
}

fn resolve_pdb(path: &Path, offsets: &[u64]) -> Result<Vec<Vec<Location>>, Error> {
    let fail = |why: String| Error::Unreadable(path.to_owned(), why);
    let file = File::open(path).map_err(|e| fail(e.to_string()))?;
    let pdb = PDB::open(BufReader::new(file)).map_err(|e| fail(e.to_string()))?;
    let data = pdb_addr2line::ContextPdbData::try_from_pdb(pdb).map_err(|e| fail(e.to_string()))?;
    let context = data.make_context().map_err(|e| fail(e.to_string()))?;
    let mut out = Vec::with_capacity(offsets.len());
    for offset in offsets {
        let found = u32::try_from(*offset)
            .ok()
            .and_then(|rva| context.find_frames(rva).ok().flatten());
        out.push(found.map_or_else(Vec::new, |function| {
            function
                .frames
                .into_iter()
                .map(|f| Location {
                    function: f.function,
                    file: f.file.map(|p| p.into_owned()),
                    line: f.line,
                })
                .collect()
        }));
    }
    Ok(out)
}
