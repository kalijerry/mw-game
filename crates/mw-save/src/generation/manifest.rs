//! 第 N 代清单：规范文本格式，末行校验和覆盖其余全部字节。

use super::names::{is_main, valid_slug, Pos3};
use crate::error::SaveError;
use crate::region::checksum;
use std::collections::{BTreeMap, BTreeSet};

const HEADER: &str = "mw-save-manifest 2";

/// 清单里对一个文件的引用。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRef {
    /// 目录内文件名。
    pub name: String,
    /// 字节数。
    pub len: u64,
    /// 内容校验和。
    pub sum: u32,
}

impl FileRef {
    pub(crate) fn of(name: String, bytes: &[u8]) -> Self {
        Self {
            name,
            len: bytes.len() as u64,
            sum: checksum(bytes),
        }
    }
}

/// 一代存档的完整文件清单。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    /// 代号。
    pub gen: u64,
    /// 上一代代号。
    pub prev: Option<u64>,
    /// 写出时的游戏时间，仅展示。
    pub time_ms: u64,
    /// 世界元数据文件。
    pub meta: FileRef,
    /// 区域文件，按坐标升序。
    pub regions: BTreeMap<Pos3, FileRef>,
    /// 状态域文件，按域名升序。
    pub domains: BTreeMap<String, FileRef>,
    /// 声明过的非主维度（`FileSlug`）。只有主维度时为空，清单文本与单维度时逐字节相同。
    pub dims: BTreeSet<String>,
    /// 非主维度的区域文件，按（维度，坐标）升序。
    pub dim_regions: BTreeMap<(String, Pos3), FileRef>,
    /// 非主维度的状态域文件，按（维度，域名）升序。
    pub dim_domains: BTreeMap<(String, String), FileRef>,
}

fn bad(what: &str) -> SaveError {
    SaveError::Corrupt(format!("清单：{what}"))
}

impl Manifest {
    /// 写成规范文本。
    pub fn to_text(&self) -> String {
        let mut s = format!("{HEADER}\ngen {}\n", self.gen);
        match self.prev {
            Some(p) => s.push_str(&format!("prev {p}\n")),
            None => s.push_str("prev none\n"),
        }
        s.push_str(&format!("time_ms {}\n", self.time_ms));
        for d in &self.dims {
            s.push_str(&format!("dim {d}\n"));
        }
        let m = &self.meta;
        s.push_str(&format!("meta {} {} {:08x}\n", m.name, m.len, m.sum));
        for (r, f) in &self.regions {
            s.push_str(&format!(
                "region {} {} {} {} {} {:08x}\n",
                r[0], r[1], r[2], f.name, f.len, f.sum
            ));
        }
        for ((d, r), f) in &self.dim_regions {
            s.push_str(&format!(
                "region {d} {} {} {} {} {} {:08x}\n",
                r[0], r[1], r[2], f.name, f.len, f.sum
            ));
        }
        for (d, f) in &self.domains {
            s.push_str(&format!("domain {d} {} {} {:08x}\n", f.name, f.len, f.sum));
        }
        for ((dim, d), f) in &self.dim_domains {
            s.push_str(&format!(
                "domain {dim} {d} {} {} {:08x}\n",
                f.name, f.len, f.sum
            ));
        }
        let sum = checksum(s.as_bytes());
        s.push_str(&format!("checksum {sum:08x}\n"));
        s
    }

    /// 解析并校验。末行校验和不符、未知行、缺必需行都按损坏处理。
    pub fn from_text(text: &str) -> Result<Self, SaveError> {
        let cut = text.rfind("checksum ").ok_or_else(|| bad("缺少校验和行"))?;
        let (body, tail) = text.split_at(cut);
        let want = tail
            .trim_end()
            .strip_prefix("checksum ")
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .ok_or_else(|| bad("校验和行不对"))?;
        if checksum(body.as_bytes()) != want {
            return Err(bad("校验不符"));
        }
        let mut lines = body.lines();
        if lines.next() != Some(HEADER) {
            return Err(bad("文件头不对"));
        }
        let (mut gen, mut prev, mut time, mut meta) = (None, None, None, None);
        let (mut regions, mut domains) = (BTreeMap::new(), BTreeMap::new());
        let (mut dims, mut dim_regions, mut dim_domains) =
            (BTreeSet::new(), BTreeMap::new(), BTreeMap::new());
        for line in lines {
            let w: Vec<&str> = line.split(' ').collect();
            let num = |s: &str| s.parse::<u64>().map_err(|_| bad("数字不对"));
            let hex = |s: &str| u32::from_str_radix(s, 16).map_err(|_| bad("校验和不对"));
            match w.as_slice() {
                ["gen", n] => gen = Some(num(n)?),
                ["dim", d] if valid_slug(d) && !is_main(d) => {
                    dims.insert((*d).to_string());
                }
                ["prev", "none"] => prev = Some(None),
                ["prev", n] => prev = Some(Some(num(n)?)),
                ["time_ms", n] => time = Some(num(n)?),
                ["meta", name, len, sum] => {
                    meta = Some(FileRef {
                        name: (*name).into(),
                        len: num(len)?,
                        sum: hex(sum)?,
                    });
                }
                ["region", x, y, z, name, len, sum] => {
                    let p = [x, y, z].map(|v| v.parse::<i32>());
                    let [Ok(x), Ok(y), Ok(z)] = p else {
                        return Err(bad("区域坐标不对"));
                    };
                    let f = FileRef {
                        name: (*name).into(),
                        len: num(len)?,
                        sum: hex(sum)?,
                    };
                    regions.insert([x, y, z], f);
                }
                ["region", dim, x, y, z, name, len, sum] if valid_slug(dim) => {
                    let p = [x, y, z].map(|v| v.parse::<i32>());
                    let [Ok(x), Ok(y), Ok(z)] = p else {
                        return Err(bad("区域坐标不对"));
                    };
                    let f = FileRef {
                        name: (*name).into(),
                        len: num(len)?,
                        sum: hex(sum)?,
                    };
                    dim_regions.insert(((*dim).to_string(), [x, y, z]), f);
                }
                ["domain", dim, d, name, len, sum] if valid_slug(dim) => {
                    let f = FileRef {
                        name: (*name).into(),
                        len: num(len)?,
                        sum: hex(sum)?,
                    };
                    dim_domains.insert(((*dim).to_string(), (*d).to_string()), f);
                }
                ["domain", d, name, len, sum] => {
                    let f = FileRef {
                        name: (*name).into(),
                        len: num(len)?,
                        sum: hex(sum)?,
                    };
                    domains.insert((*d).to_string(), f);
                }
                _ => return Err(bad("未知行")),
            }
        }
        Ok(Manifest {
            gen: gen.ok_or_else(|| bad("缺 gen"))?,
            prev: prev.ok_or_else(|| bad("缺 prev"))?,
            time_ms: time.ok_or_else(|| bad("缺 time_ms"))?,
            meta: meta.ok_or_else(|| bad("缺 meta"))?,
            regions,
            domains,
            dims,
            dim_regions,
            dim_domains,
        })
        .and_then(|m| m.check_dims())
    }

    /// 非主维度的文件必须属于已声明的维度。
    fn check_dims(self) -> Result<Self, SaveError> {
        let used = self
            .dim_regions
            .keys()
            .map(|k| &k.0)
            .chain(self.dim_domains.keys().map(|k| &k.0));
        for d in used {
            if !self.dims.contains(d) || is_main(d) {
                return Err(bad("文件属于未声明的维度"));
            }
        }
        Ok(self)
    }

    /// 本清单引用的全部文件名。
    pub fn files(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.meta.name.as_str())
            .chain(self.regions.values().map(|f| f.name.as_str()))
            .chain(self.domains.values().map(|f| f.name.as_str()))
            .chain(self.dim_regions.values().map(|f| f.name.as_str()))
            .chain(self.dim_domains.values().map(|f| f.name.as_str()))
    }
}
