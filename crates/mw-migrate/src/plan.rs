//! 存档文件分类、只读探测与升级计划生成。

use crate::{
    codec, FileKind, FileProbe, MigrateError, Probe, Refusal, Registry, SaveFs, Scope, Targets,
};
/// 迁移日志文件名。
pub const JOURNAL: &str = "migrate.journal";
/// 世界元数据文件名。
pub const META: &str = "world.txt";
/// 独占打开存档目录时创建的锁文件名。
pub const LOCK_FILE: &str = ".mw-lock";

/// 判断目录名是否为合法的 `backup.v<版本>.<标识>` 备份目录名。
pub fn backup(name: &str) -> bool {
    let Some((v, id)) = name
        .strip_prefix("backup.v")
        .and_then(|s| s.split_once('.'))
    else {
        return false;
    };
    let (stamp, suffix_ok) = match id.split_once('-') {
        Some((s, n)) => (s, !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())),
        None => (id, true),
    };
    !v.is_empty()
        && v.bytes().all(|b| b.is_ascii_digit())
        && stamp.len() >= 4
        && stamp.bytes().all(|b| b.is_ascii_digit())
        && suffix_ok
}
/// 根据相对路径识别文件对应的 [`FileKind`]。
pub fn kind(name: &str) -> FileKind {
    if let Some((dir, _)) = name.split_once('/') {
        return if backup(dir) {
            FileKind::Backup
        } else {
            FileKind::Unknown
        };
    }
    if name == META {
        return FileKind::Meta;
    }
    if name == JOURNAL {
        return FileKind::Journal;
    }
    if name == LOCK_FILE {
        return FileKind::Lock;
    }
    if name.ends_with(".corrupt") {
        return FileKind::Quarantined;
    }
    if let Some(pos) = name.strip_prefix("r.").and_then(|s| s.strip_suffix(".mwr")) {
        if pos.split('.').count() == 3 && pos.split('.').all(|x| x.parse::<i32>().is_ok()) {
            return FileKind::Region;
        }
    }
    if let Some(id) = name
        .strip_prefix("state.")
        .and_then(|s| s.strip_suffix(".mws"))
    {
        // 运行时双缓冲的备用槽文件 `<域>_alt` 与主槽同域；隔离文件不参与迁移。
        if id.ends_with("_corrupt") {
            return FileKind::Quarantined;
        }
        let id = id.strip_suffix("_alt").unwrap_or(id);
        if !id.is_empty()
            && id
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"_-".contains(&c))
        {
            return FileKind::State(id.to_owned());
        }
    }
    FileKind::Unknown
}
impl FileKind {
    /// 返回该文件类别对应的迁移 [`Scope`]；不参与版本迁移的类别返回 `None`。
    pub fn scope(&self) -> Option<Scope> {
        match self {
            Self::Meta => Some(Scope::Meta),
            Self::State(id) => Some(Scope::State(id.clone())),
            Self::Region => Some(Scope::Region),
            _ => None,
        }
    }
}
impl Targets {
    fn target(&self, scope: &Scope) -> Option<u32> {
        match scope {
            Scope::Meta => Some(self.meta),
            Scope::Region => Some(self.region),
            Scope::State(id) => self.states.get(id).copied().or_else(|| {
                let key = crate::registry::normalize_domain(id);
                self.states
                    .iter()
                    .find(|(k, _)| crate::registry::normalize_domain(k) == key)
                    .map(|(_, &v)| v)
            }),
        }
    }
}
/// 只读扫描存档目录并采集每个文件的类别、版本号与校验状态。
pub fn probe(fs: &dyn SaveFs, _: &Targets) -> Result<Probe, MigrateError> {
    let mut files = Vec::new();
    for name in fs.list()? {
        let kind = kind(&name);
        let mut f = FileProbe {
            name,
            kind,
            version: None,
            checksum_ok: true,
        };
        if let Some(scope) = f.kind.scope() {
            let bytes = fs.read(&f.name)?;
            f.version = codec::version(&scope, &bytes);
            f.checksum_ok = codec::decode(&scope, &bytes).is_ok();
        }
        files.push(f)
    }
    Ok(Probe { files })
}

/// 单个待迁移文件的升级任务。
pub struct Job {
    /// 相对存档根目录的文件名。
    pub name: String,
    /// 文件所属作用域。
    pub scope: Scope,
    /// 起始版本号。
    pub from: u32,
    /// 目标版本号。
    pub to: u32,
}
/// 一次迁移的完整执行计划。
pub struct Plan {
    /// 元数据 `world.txt` 的当前版本号。
    pub version: u32,
    /// 校验失败、待隔离的非元数据文件名列表。
    pub bad: Vec<String>,
    /// 待按序执行的升级任务（`world.txt` 排在最后）。
    pub jobs: Vec<Job>,
}
/// 根据探测结果、目标版本与注册表生成迁移计划，或在无法升级时返回 [`Refusal`]。
pub fn plan(p: &Probe, t: &Targets, r: &Registry) -> Result<Plan, Refusal> {
    let mut work = Plan {
        version: 0,
        bad: vec![],
        jobs: vec![],
    };
    let meta = p
        .files
        .iter()
        .find(|f| f.kind == FileKind::Meta)
        .ok_or_else(|| Refusal::MetaCorrupt("missing metadata".into()))?;
    for f in &p.files {
        let Some(scope) = f.kind.scope() else {
            continue;
        };
        if scope != Scope::Meta && !f.checksum_ok {
            continue;
        }
        if let (Some(found), Some(supported)) = (f.version, t.target(&scope)) {
            if found > supported {
                return Err(Refusal::TooNew {
                    name: f.name.clone(),
                    found,
                    supported,
                });
            }
        }
    }
    if !meta.checksum_ok {
        return Err(Refusal::MetaCorrupt("invalid metadata".into()));
    }
    work.version = meta
        .version
        .ok_or_else(|| Refusal::MetaCorrupt("missing version".into()))?;
    for f in &p.files {
        let Some(scope) = f.kind.scope() else {
            continue;
        };
        if !f.checksum_ok {
            work.bad.push(f.name.clone());
            continue;
        }
        let (Some(from), Some(to)) = (f.version, t.target(&scope)) else {
            continue;
        };
        if from == to {
            continue;
        }
        if let Err(MigrateError::NoPath { scope, at }) = r.plan(&scope, from, to) {
            return Err(Refusal::NoPath { scope, at });
        }
        work.jobs.push(Job {
            name: f.name.clone(),
            scope,
            from,
            to,
        })
    }
    work.jobs.sort_by_key(|j| j.scope == Scope::Meta);
    Ok(work)
}
