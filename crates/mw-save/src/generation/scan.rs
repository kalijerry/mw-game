//! 开档时找出最新的完整两代。

use super::io::SaveIo;
use super::manifest::{FileRef, Manifest};
use super::names;
use super::store::verify;
use crate::error::SaveError;

/// 和提交撞上时最多重扫这么多次。
const RESCANS: usize = 16;

/// 一次扫描的结果。
pub(super) struct Scan {
    pub(super) next_gen: u64,
    /// 新的在前，至多两代。
    pub(super) found: Vec<Manifest>,
    pub(super) problems: Vec<String>,
    /// 最新的清单不完整。
    pub(super) fell_back: bool,
}

/// 扫到没有问题，或清单列表在扫描期间没变过为止。列表没变，问题就是盘上真有的。
pub(super) fn settled(io: &dyn SaveIo) -> Result<Scan, SaveError> {
    let mut gens = list(io)?;
    for _ in 0..RESCANS {
        let res = scan(io, &gens);
        if res.as_ref().is_ok_and(|s| s.problems.is_empty()) {
            return res;
        }
        let now = list(io)?;
        if now == gens {
            return res;
        }
        gens = now;
    }
    scan(io, &gens)
}

/// 盘上的清单代号，新的在前。
fn list(io: &dyn SaveIo) -> Result<Vec<u64>, SaveError> {
    let mut gens: Vec<u64> = io
        .list()?
        .iter()
        .filter_map(|n| names::parse_manifest(n))
        .collect();
    gens.sort_unstable_by(|a, b| b.cmp(a));
    Ok(gens)
}

fn scan(io: &dyn SaveIo, gens: &[u64]) -> Result<Scan, SaveError> {
    let mut problems = Vec::new();
    let mut found: Vec<Manifest> = Vec::new();
    for g in gens {
        let name = names::manifest_name(*g);
        let res = io
            .read(&name)
            .and_then(|b| Manifest::from_text(&String::from_utf8_lossy(&b)))
            // 文件名里的代号必须等于清单正文的代号，复制或改名的清单不能冒充另一代。
            .and_then(|m| {
                if m.gen == *g {
                    Ok(m)
                } else {
                    Err(SaveError::Corrupt(format!(
                        "清单文件名是第 {g} 代，正文却是第 {} 代",
                        m.gen
                    )))
                }
            })
            .and_then(|m| complete(io, &m, found.first()).map(|()| m));
        match res {
            // 更新的格式版本不是损坏：必须拒绝打开，不能退回上一代再被后续存档覆盖。
            Err(e @ SaveError::Version(_)) => return Err(e),
            Ok(m) => found.push(m),
            Err(e) => problems.push(format!("第 {g} 代不完整：{e}")),
        }
        if found.len() == 2 {
            break;
        }
    }
    if found.is_empty() && !gens.is_empty() {
        return Err(SaveError::Corrupt(format!(
            "没有完整的一代：{}",
            problems.join("；")
        )));
    }
    Ok(Scan {
        next_gen: gens.first().map_or(1, |g| g + 1),
        fell_back: found.first().map(|m| m.gen) != gens.first().copied(),
        found,
        problems,
    })
}

/// 清单自身有效，且元数据、状态域校验通过，区域基础文件与增量补丁存在且字节数相符。
fn complete(io: &dyn SaveIo, m: &Manifest, checked: Option<&Manifest>) -> Result<(), SaveError> {
    verify(io, &m.meta, true)?;
    // 代文件不可覆盖。仅在本轮扫描内复用完整一代中引用完全一致的域，
    // 包括文件名、字节数、校验算法和校验和。重扫或重新开档都从头校验。
    let main = m.domains.iter().filter_map(|(key, file)| {
        (checked.and_then(|prev| prev.domains.get(key)) != Some(file)).then_some(file)
    });
    let other = m.dim_domains.iter().filter_map(|(key, file)| {
        (checked.and_then(|prev| prev.dim_domains.get(key)) != Some(file)).then_some(file)
    });
    check_domains(io, &main.chain(other).collect::<Vec<_>>())?;
    for f in m
        .regions
        .values()
        .chain(m.dim_regions.values())
        .chain(m.region_deltas.values().flatten())
        .chain(m.dim_region_deltas.values().flatten())
    {
        verify(io, f, false)?;
    }
    Ok(())
}

fn check_batch(io: &dyn SaveIo, files: &[&FileRef]) -> Result<(), SaveError> {
    for file in files {
        verify(io, file, true)?;
    }
    Ok(())
}

/// 大存档有上万个小文件。把读取分成有界的连续批次，仍按清单顺序报告第一个错误。
fn check_domains(io: &dyn SaveIo, files: &[&FileRef]) -> Result<(), SaveError> {
    use std::thread;

    const MIN_BATCH: usize = 256;
    if files.len() < 2 * MIN_BATCH {
        return check_batch(io, files);
    }
    let Some(reader) = io.parallel_reader() else {
        return check_batch(io, files);
    };
    let workers = thread::available_parallelism()
        .map_or(1, usize::from)
        .min(8)
        .min(files.len() / MIN_BATCH);
    let batch = files.len().div_ceil(workers);
    thread::scope(|scope| {
        let mut jobs = Vec::new();
        let mut rest = files;
        while rest.len() > batch {
            let (part, tail) = rest.split_at(batch);
            let job = thread::Builder::new()
                .name("save-check".into())
                .spawn_scoped(scope, move || check_batch(reader, part));
            // 线程不足时剩下的文件都由当前线程校验。
            let Ok(job) = job else { break };
            jobs.push(job);
            rest = tail;
        }
        let last = check_batch(reader, rest);
        for job in jobs {
            job.join()
                .unwrap_or_else(|e| std::panic::resume_unwind(e))?;
        }
        last
    })
}
