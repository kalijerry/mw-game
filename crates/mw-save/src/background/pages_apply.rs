//! 分页批次的后台编码与事务准备：校验域名、目录版本与单页上限后生成写入集合。

use super::limits::TempBudget;
use super::pages::PagedBatch;
use crate::error::SaveError;
use crate::generation::{CommitTx, GenStore, SaveIo};
use crate::paged::{
    decode_directory, encode_directory, encode_page, is_page_directory, page_domain_name,
    validate_domain, Entry, MAX_PAGES, MAX_PAGE_BYTES,
};
use crate::region::checksum;
use std::collections::{BTreeMap, BTreeSet};

type DomKey = (String, String);

/// 已准备好的分页写入与删除操作；只在全部编码与校验通过后才应用到事务。
pub(super) struct PreparedPages {
    puts: Vec<(String, String, Vec<u8>)>,
    dels: Vec<(String, String)>,
}

impl PreparedPages {
    pub(super) fn apply<Io: SaveIo>(self, tx: &mut CommitTx<'_, Io>) {
        for (dim, name) in self.dels {
            tx.remove_domain_in(&dim, &name);
        }
        for (dim, name, bytes) in self.puts {
            tx.put_domain_in(&dim, &name, bytes);
        }
    }
}

/// 在写盘线程内编码脏页并校验上限与目录版本；全部通过才返回可应用到事务的写入集合。
pub(super) fn prepare_paged_batch<Io: SaveIo>(
    store: &GenStore<Io>,
    batch: &PagedBatch,
    temp: &TempBudget,
) -> Result<PreparedPages, SaveError> {
    if batch.is_empty() {
        return Ok(PreparedPages {
            puts: Vec::new(),
            dels: Vec::new(),
        });
    }
    let mut domains: BTreeSet<DomKey> = BTreeSet::new();
    for d in &batch.dirty {
        validate_domain(&d.domain)?;
        domains.insert((d.dim.clone(), d.domain.clone()));
    }
    for r in &batch.removed {
        validate_domain(&r.domain)?;
        domains.insert((r.dim.clone(), r.domain.clone()));
    }
    for r in &batch.roots {
        validate_domain(&r.domain)?;
        domains.insert((r.dim.clone(), r.domain.clone()));
    }
    let mut puts = Vec::new();
    let mut dels = Vec::new();
    for (dim, domain) in domains {
        let existing = store.read_domain_in(&dim, &domain)?;
        let (mut root, mut entries) = match existing {
            Some(bytes) if is_page_directory(&bytes) => {
                let d = decode_directory(&bytes)?;
                (d.root, d.entries)
            }
            _ => (Vec::new(), BTreeMap::new()),
        };
        if let Some(r) = batch
            .roots
            .iter()
            .find(|r| r.dim == dim && r.domain == domain)
        {
            root = r.root.to_vec();
        }
        let mut touched_remove = false;
        for r in batch
            .removed
            .iter()
            .filter(|r| r.dim == dim && r.domain == domain)
        {
            if entries.remove(&r.key).is_some() {
                touched_remove = true;
                dels.push((dim.clone(), page_domain_name(&domain, r.key)));
            }
        }
        let mut encoded_any = false;
        for d in batch
            .dirty
            .iter()
            .filter(|d| d.dim == dim && d.domain == domain)
        {
            if entries.get(&d.key).is_some_and(|e| e.rev == d.rev) {
                continue;
            }
            let _guard = temp.acquire(d.temp_bytes);
            let payload = d.snapshot.encode();
            let _enc = temp.acquire(payload.len());
            let bytes = encode_page(&domain, d.key, d.rev, &payload);
            if bytes.len() > MAX_PAGE_BYTES {
                return Err(SaveError::Corrupt(format!(
                    "分页域：{domain} 第 {} 页超过单页上限",
                    d.key
                )));
            }
            let entry = Entry {
                rev: d.rev,
                len: bytes.len() as u64,
                sum: checksum(&bytes),
            };
            entries.insert(d.key, entry);
            if entries.len() > MAX_PAGES {
                return Err(SaveError::Corrupt(format!("分页域：{domain} 页数超限")));
            }
            puts.push((dim.clone(), page_domain_name(&domain, d.key), bytes));
            encoded_any = true;
        }
        let root_updated = batch
            .roots
            .iter()
            .any(|r| r.dim == dim && r.domain == domain);
        if encoded_any || touched_remove || root_updated {
            puts.push((dim, domain, encode_directory(&root, &entries)));
        }
    }
    Ok(PreparedPages { puts, dels })
}
