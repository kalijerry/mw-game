//! 打开单个符号文件，按模块内偏移查源码位置。

use object::read::{Object, ObjectSegment, ObjectSymbol};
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
        path: PathBuf,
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
        let base = image_base(path).map_err(unreadable)?;
        Ok(Symbols(Kind::Dwarf {
            path: path.to_owned(),
            loader: Box::new(loader),
            base,
        }))
    }

    /// 含这个偏移的那个函数（不算内联）占的范围 `[开始, 结束)`，单位是模块内偏移。
    pub fn function_range(&self, offset: u64) -> Result<Option<(u64, u64)>, Error> {
        match &self.0 {
            Kind::Pdb(path) => with_pdb(path, |context| {
                let found = u32::try_from(offset)
                    .ok()
                    .and_then(|rva| context.find_frames(rva).ok().flatten());
                Ok(found.and_then(|f| Some((u64::from(f.start_rva), u64::from(f.end_rva?)))))
            }),
            Kind::Dwarf { path, base, .. } => {
                let fail = |why: String| Error::Unreadable(path.clone(), why);
                let data = std::fs::read(path).map_err(|e| fail(e.to_string()))?;
                let file = object::File::parse(&*data).map_err(|e| fail(e.to_string()))?;
                let address = base.wrapping_add(offset);
                Ok(file
                    .symbols()
                    .filter(|s| s.size() > 0)
                    .find(|s| (s.address()..s.address() + s.size()).contains(&address))
                    .map(|s| (s.address() - base, s.address() + s.size() - base)))
            }
        }
    }

    /// 查一批模块内偏移，每个给出从最内层内联到所在函数的各层位置；查不到时是空表。
    pub fn resolve(&self, offsets: &[u64]) -> Result<Vec<Vec<Location>>, Error> {
        match &self.0 {
            Kind::Pdb(path) => resolve_pdb(path, offsets),
            Kind::Dwarf { loader, base, .. } => Ok(offsets
                .iter()
                .map(|offset| resolve_dwarf(loader, base.wrapping_add(*offset)))
                .collect()),
        }
    }
}

/// 模块偏移 0 在这份文件里对应的地址。Mach-O 没有现成的字段，取 `__TEXT` 段的起点。
fn image_base(path: &Path) -> Result<u64, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let file = object::File::parse(&*data).map_err(|e| e.to_string())?;
    Ok(base_of(&file))
}

/// 见 [`image_base`]。
pub(crate) fn base_of(file: &object::File<'_>) -> u64 {
    if file.format() != object::BinaryFormat::MachO {
        return file.relative_address_base();
    }
    file.segments()
        .find(|s| s.name() == Ok(Some("__TEXT")))
        .map_or(0, |s| s.address())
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
    // 只带行号的符号里，没有内联过别人的函数不记名字，从符号表补。
    let symbol = || {
        let name = loader.find_symbol(address)?;
        Some(addr2line::demangle_auto(name.into(), None).into_owned())
    };
    match out.last_mut() {
        Some(outer) if outer.function.is_none() => outer.function = symbol(),
        Some(_) => {}
        None => out.extend(symbol().map(|name| Location {
            function: Some(name),
            file: None,
            line: None,
        })),
    }
    out
}

type PdbContext<'a, 's> = pdb_addr2line::Context<'a, 's>;

fn with_pdb<T>(
    path: &Path,
    run: impl FnOnce(&PdbContext<'_, '_>) -> Result<T, Error>,
) -> Result<T, Error> {
    let fail = |why: String| Error::Unreadable(path.to_owned(), why);
    let file = File::open(path).map_err(|e| fail(e.to_string()))?;
    let pdb = PDB::open(BufReader::new(file)).map_err(|e| fail(e.to_string()))?;
    let data = pdb_addr2line::ContextPdbData::try_from_pdb(pdb).map_err(|e| fail(e.to_string()))?;
    let context = data.make_context().map_err(|e| fail(e.to_string()))?;
    run(&context)
}

fn resolve_pdb(path: &Path, offsets: &[u64]) -> Result<Vec<Vec<Location>>, Error> {
    with_pdb(path, |context| {
        Ok(offsets
            .iter()
            .map(|offset| pdb_places(context, *offset))
            .collect())
    })
}

fn pdb_places(context: &PdbContext<'_, '_>, offset: u64) -> Vec<Location> {
    let found = u32::try_from(offset)
        .ok()
        .and_then(|rva| context.find_frames(rva).ok().flatten());
    found.map_or_else(Vec::new, |function| {
        function
            .frames
            .into_iter()
            .map(|f| Location {
                function: f.function,
                file: f.file.map(|p| p.into_owned()),
                line: f.line,
            })
            .collect()
    })
}
