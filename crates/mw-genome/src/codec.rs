//! 轻量小端二进制编解码器与基因组版本化序列化规则。

use crate::{AlleleIx, Gene, Genome, Schema};
use std::collections::BTreeMap;

/// 小端二进制编码缓冲区。
#[derive(Default)]
pub struct Enc(Vec<u8>);

impl Enc {
    /// 创建空编码器。
    pub fn new() -> Self {
        Self::default()
    }

    /// 写入一个 `u8`。
    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }
    /// 以小端序写入一个 `u16`。
    pub fn u16(&mut self, v: u16) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    /// 以小端序写入一个 `u32`。
    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    /// 以小端序写入一个 `u64`。
    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    /// 写入带 `u32` 长度前缀的原始字节切片。
    pub fn bytes(&mut self, v: &[u8]) -> &mut Self {
        self.u32(u32::try_from(v.len()).expect("byte string exceeds u32 length"));
        self.0.extend_from_slice(v);
        self
    }
    /// 写入带 `u32` 长度前缀的 UTF-8 字符串。
    pub fn str(&mut self, v: &str) -> &mut Self {
        self.bytes(v.as_bytes())
    }
    /// 取出已编码字节并清空内部缓冲区。
    pub fn finish(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.0)
    }
}

/// 小端二进制解码游标。
pub struct Dec<'a>(&'a [u8]);

impl<'a> Dec<'a> {
    /// 从给定字节切片创建解码游标。
    pub fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (part, rest) = self.0.split_at_checked(n).ok_or("truncated record")?;
        self.0 = rest;
        Ok(part)
    }
    fn fixed<const N: usize>(&mut self) -> Result<[u8; N], String> {
        self.take(N)?
            .try_into()
            .map_err(|_| "invalid length".into())
    }
    /// 读取一个 `u8`。
    pub fn u8(&mut self) -> Result<u8, String> {
        Ok(self.fixed::<1>()?[0])
    }
    /// 以小端序读取一个 `u16`。
    pub fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.fixed()?))
    }
    /// 以小端序读取一个 `u32`。
    pub fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.fixed()?))
    }
    /// 以小端序读取一个 `u64`。
    pub fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.fixed()?))
    }
    /// 读取带 `u32` 长度前缀的原始字节切片。
    pub fn bytes(&mut self) -> Result<&'a [u8], String> {
        let n = self.u32()?;
        self.take(n as usize)
    }
    /// 读取带 `u32` 长度前缀并校验为 UTF-8 的字符串切片。
    pub fn str(&mut self) -> Result<&'a str, String> {
        std::str::from_utf8(self.bytes()?).map_err(|e| e.to_string())
    }
    /// 判断是否已读取到字节流末尾。
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// 返回尚未消费的剩余字节数。
    pub fn remaining(&self) -> usize {
        self.0.len()
    }
    /// 确认没有多余尾部字节。
    pub fn finish(&self) -> Result<(), String> {
        if self.is_empty() {
            Ok(())
        } else {
            Err("trailing bytes".into())
        }
    }
}

/// 未知等位基因的回退映射表（旧等位名到新等位名）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fallbacks(
    /// 旧等位名到新等位名的映射。
    pub BTreeMap<String, String>,
);

/// 基因组解码期间触发等位回退改写的累计记录。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RewriteLog {
    /// `(旧等位名, 新等位名)` 到改写次数的映射。
    pub rows: BTreeMap<(String, String), u32>,
}

const GENOME_VERSION: u8 = 1;

/// 将已校验的基因组按基因位与等位标识写入编码器。
///
/// 每个基因位同时保存标识与已鉴定标记，因此重排基因表顺序不会改变语义。
pub fn write_genome(e: &mut Enc, s: &Schema, g: &Genome) {
    e.u8(GENOME_VERSION).str(&s.kind).u8(s.loci.len() as u8);
    for (i, locus) in s.loci.iter().enumerate() {
        let pair = g.genes[i];
        e.str(&locus.id)
            .str(&locus.alleles[pair.first as usize].id)
            .str(&locus.alleles[pair.second as usize].id)
            .u8(u8::from(g.is_identified(i)));
    }
}

/// 解码并校验基因组；未知等位按 `fb` 回退，全部记录解码成功后才写入 `log`。
pub fn read_genome(
    d: &mut Dec,
    s: &Schema,
    fb: &Fallbacks,
    log: &mut RewriteLog,
) -> Result<Genome, String> {
    if d.u8()? != GENOME_VERSION {
        return Err("unknown genome version".into());
    }
    if d.str()? != s.kind {
        return Err("unexpected genome kind".into());
    }
    let n = usize::from(d.u8()?);
    if n != s.loci.len() || n > 32 {
        return Err("unexpected locus count".into());
    }
    let mut g = Genome {
        genes: vec![Gene::pure(0); n],
        identified: 0,
    };
    let mut seen = 0u32;
    let mut changes = Vec::new();
    for _ in 0..n {
        let id = d.str()?;
        let i = s.locus(id).ok_or_else(|| format!("unknown locus {id}"))?;
        if seen & (1 << i) != 0 {
            return Err(format!("duplicate locus {id}"));
        }
        seen |= 1 << i;
        let mut read = || -> Result<AlleleIx, String> {
            let name = d.str()?;
            if let Some(a) = s.allele(i, name) {
                return Ok(a);
            }
            let new =
                fb.0.get(name)
                    .ok_or_else(|| format!("unknown allele {id}/{name}"))?;
            let a = s
                .allele(i, new)
                .ok_or_else(|| format!("unknown fallback {id}/{new}"))?;
            changes.push((name.to_owned(), new.clone()));
            Ok(a)
        };
        g.genes[i] = Gene {
            first: read()?,
            second: read()?,
        };
        match d.u8()? {
            0 => (),
            1 => g.identify(i),
            _ => return Err("invalid identification flag".into()),
        }
    }
    // A corrupt tail must never count as a successful fallback.
    for key in changes {
        let count = log.rows.entry(key).or_default();
        *count = count.saturating_add(1);
    }
    Ok(g)
}
