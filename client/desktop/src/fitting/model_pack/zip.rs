//! 安全读取 `.zip` 玩家模型包：仅在内存中解压校验过的小文件，不落盘、不执行脚本。

use flate2::read::DeflateDecoder;
use std::collections::BTreeMap;
use std::io::Read;

/// 压缩包单个条目的安全读取结果。
pub(super) struct ArchiveEntry {
    pub(super) bytes: Vec<u8>,
}

/// 压缩包读取时的大小与数量上限。
pub(super) struct Limits {
    pub(super) max_archive_bytes: usize,
    pub(super) max_entries: usize,
    pub(super) max_total_bytes: usize,
    pub(super) max_entry_bytes: fn(&str) -> Result<usize, EntryReject>,
}

/// 归档校验失败的具体原因。
pub(super) enum EntryReject {
    Disallowed(String),
}

/// 读取错误，供界面给出明确提示。
pub(super) enum ZipError {
    BadZip(String),
    TooManyEntries,
    Disallowed(String),
    Duplicate(String),
    ZipBomb,
    BadCrc(String),
    TooLarge,
}

const SIG_EOCD: u32 = 0x0605_4b50;
const SIG_CD: u32 = 0x0201_4b50;
const SIG_LFH: u32 = 0x0403_4b50;

fn le16(data: &[u8], off: usize) -> Option<u16> {
    let slice = data.get(off..off + 2)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn le32(data: &[u8], off: usize) -> Option<u32> {
    let slice = data.get(off..off + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn find_eocd(data: &[u8]) -> Option<usize> {
    if data.len() < 22 {
        return None;
    }
    let start = data.len().saturating_sub(22 + 65_535);
    for off in (start..=data.len() - 22).rev() {
        if le32(data, off) == Some(SIG_EOCD) {
            let comment = usize::from(le16(data, off + 20)?);
            if off + 22 + comment == data.len() {
                return Some(off);
            }
        }
    }
    None
}

fn is_safe_path(name: &str) -> bool {
    if name.is_empty()
        || name.starts_with('/')
        || name.contains('\\')
        || name.contains('\0')
        || name.contains(':')
    {
        return false;
    }
    let trimmed = name.trim_end_matches('/');
    !trimmed.is_empty()
        && trimmed
            .split('/')
            .all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

/// 解析并校验压缩包内的全部普通文件条目。
pub(super) fn read_zip(
    data: &[u8],
    limits: &Limits,
) -> Result<BTreeMap<String, ArchiveEntry>, ZipError> {
    if data.len() > limits.max_archive_bytes {
        return Err(ZipError::TooLarge);
    }
    let eocd = find_eocd(data).ok_or_else(|| ZipError::BadZip("missing EOCD".into()))?;
    let disk_no = le16(data, eocd + 4).unwrap_or(1);
    let cd_disk = le16(data, eocd + 6).unwrap_or(1);
    let disk_entries = le16(data, eocd + 8).unwrap_or(0);
    let total_entries = le16(data, eocd + 10).unwrap_or(0);
    let cd_size = le32(data, eocd + 12).unwrap_or(u32::MAX);
    let cd_offset = le32(data, eocd + 16).unwrap_or(u32::MAX);
    if disk_no != 0 || cd_disk != 0 || disk_entries != total_entries {
        return Err(ZipError::BadZip("multi-disk archive unsupported".into()));
    }
    if total_entries == u16::MAX || cd_size == u32::MAX || cd_offset == u32::MAX {
        return Err(ZipError::BadZip("zip64 unsupported".into()));
    }
    if usize::from(total_entries) > limits.max_entries {
        return Err(ZipError::TooManyEntries);
    }
    let mut cursor = cd_offset as usize;
    let cd_end = cursor
        .checked_add(cd_size as usize)
        .filter(|&end| end <= eocd)
        .ok_or_else(|| ZipError::BadZip("central directory out of bounds".into()))?;

    let mut out = BTreeMap::new();
    let mut total_bytes = 0usize;
    for _ in 0..total_entries {
        if cursor + 46 > cd_end || le32(data, cursor) != Some(SIG_CD) {
            return Err(ZipError::BadZip("bad central directory header".into()));
        }
        let version_made = le16(data, cursor + 4).unwrap_or(0);
        let flags = le16(data, cursor + 8).unwrap_or(0);
        let method = le16(data, cursor + 10).unwrap_or(0);
        let crc = le32(data, cursor + 16).unwrap_or(0);
        let comp_size = le32(data, cursor + 20).unwrap_or(0) as usize;
        let raw_size = le32(data, cursor + 24).unwrap_or(0) as usize;
        let name_len = usize::from(le16(data, cursor + 28).unwrap_or(0));
        let extra_len = usize::from(le16(data, cursor + 30).unwrap_or(0));
        let comment_len = usize::from(le16(data, cursor + 32).unwrap_or(0));
        let ext_attr = le32(data, cursor + 38).unwrap_or(0);
        let lfh_off = le32(data, cursor + 42).unwrap_or(0) as usize;
        let name_start = cursor + 46;
        let name_end = name_start
            .checked_add(name_len)
            .filter(|&e| e <= cd_end)
            .ok_or_else(|| ZipError::BadZip("entry name out of bounds".into()))?;
        let name = std::str::from_utf8(&data[name_start..name_end])
            .map_err(|_| ZipError::BadZip("non-UTF-8 entry name".into()))?;
        cursor = name_end
            .checked_add(extra_len)
            .and_then(|v| v.checked_add(comment_len))
            .filter(|&e| e <= cd_end)
            .ok_or_else(|| ZipError::BadZip("entry metadata out of bounds".into()))?;

        if flags & 0x41 != 0 {
            return Err(ZipError::BadZip(format!("encrypted entry {name}")));
        }
        // Unix/macOS 条目类型位：若设置了文件类型，则仅允许普通文件或目录。
        let os = version_made >> 8;
        let ftype = (ext_attr >> 16) & 0o170000;
        if (os == 3 || os == 19) && ftype != 0 && ftype != 0o100000 && ftype != 0o040000 {
            return Err(ZipError::Disallowed(name.to_owned()));
        }
        if !is_safe_path(name) {
            return Err(ZipError::Disallowed(name.to_owned()));
        }
        if name.ends_with('/') {
            continue;
        }
        if out.contains_key(name) {
            return Err(ZipError::Duplicate(name.to_owned()));
        }
        let cap = (limits.max_entry_bytes)(name)
            .map_err(|EntryReject::Disallowed(who)| ZipError::Disallowed(who))?;
        let remain = limits.max_total_bytes.saturating_sub(total_bytes);
        if raw_size > cap || raw_size > remain {
            return Err(ZipError::ZipBomb);
        }

        if lfh_off.checked_add(30).is_none_or(|end| end > data.len())
            || le32(data, lfh_off) != Some(SIG_LFH)
        {
            return Err(ZipError::BadZip(format!("bad local header for {name}")));
        }
        let lfh_name_len = usize::from(le16(data, lfh_off + 26).unwrap_or(0));
        let lfh_extra_len = usize::from(le16(data, lfh_off + 28).unwrap_or(0));
        let lfh_name_start = lfh_off + 30;
        let lfh_name_end = lfh_name_start
            .checked_add(lfh_name_len)
            .filter(|&e| e <= data.len())
            .ok_or_else(|| ZipError::BadZip(format!("bad local name for {name}")))?;
        if &data[lfh_name_start..lfh_name_end] != name.as_bytes() {
            return Err(ZipError::BadZip(format!("header name mismatch for {name}")));
        }
        let payload_start = lfh_name_end
            .checked_add(lfh_extra_len)
            .ok_or_else(|| ZipError::BadZip(format!("payload offset overflow for {name}")))?;
        let payload_end = payload_start
            .checked_add(comp_size)
            .filter(|&e| e <= data.len())
            .ok_or_else(|| ZipError::BadZip(format!("payload out of bounds for {name}")))?;
        let compressed = &data[payload_start..payload_end];

        let read_cap = cap.min(remain) as u64;
        let bytes = match method {
            0 => {
                if comp_size != raw_size || comp_size as u64 > read_cap {
                    return Err(ZipError::ZipBomb);
                }
                compressed.to_vec()
            }
            8 => {
                let mut decoder = DeflateDecoder::new(compressed).take(read_cap + 1);
                let mut buf = Vec::with_capacity(raw_size.min(read_cap as usize));
                decoder
                    .read_to_end(&mut buf)
                    .map_err(|e| ZipError::BadZip(format!("{name}: {e}")))?;
                if buf.len() as u64 > read_cap {
                    return Err(ZipError::ZipBomb);
                }
                buf
            }
            other => {
                return Err(ZipError::BadZip(format!(
                    "unsupported compression method {other} for {name}"
                )));
            }
        };
        if bytes.len() != raw_size {
            return Err(ZipError::BadZip(format!("size mismatch for {name}")));
        }
        if crc32_ieee(&bytes) != crc {
            return Err(ZipError::BadCrc(name.to_owned()));
        }
        total_bytes += bytes.len();
        out.insert(name.to_owned(), ArchiveEntry { bytes });
    }
    if cursor != cd_end {
        return Err(ZipError::BadZip("trailing central directory bytes".into()));
    }
    Ok(out)
}
