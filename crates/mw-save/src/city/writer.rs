//! 流式建档只持有一组区域柱，落完配方后才由调用方发布存档元数据。

use super::{bad, location, recipe, region, region_file, HEIGHT, PILLARS};
use crate::generation::{DirIo, SaveIo};
use crate::SaveError;
use mw_coord::Coord;
use std::path::{Path, PathBuf};

/// 在新存档目录中构建不可变城市配方。
pub struct CityWriter {
    dir: PathBuf,
    region: Option<[Coord; 2]>,
    columns: [Vec<u8>; 64],
}

impl CityWriter {
    /// 调用方须独占新存档目录，配方落盘前不能写入城市元数据。
    pub fn new(dir: &Path) -> Self {
        Self {
            dir: dir.into(),
            region: None,
            columns: std::array::from_fn(|_| Vec::new()),
        }
    }

    /// 写入按 z、x 排列的 256 个模板下标，以及该柱实际引用的垂直模板。
    pub fn column(
        &mut self,
        [x, z]: [Coord; 2],
        indices: &[u8; PILLARS],
        templates: &[[u8; HEIGHT]],
        palette_len: usize,
    ) -> Result<(), SaveError> {
        if !(1..=PILLARS).contains(&templates.len())
            || indices.iter().any(|&i| usize::from(i) >= templates.len())
            || templates
                .iter()
                .flatten()
                .any(|&slot| usize::from(slot) >= palette_len)
        {
            return Err(bad("柱模板或调色板越界"));
        }
        let (region, i) = location(x, z);
        if self.region != Some(region) {
            self.flush_region()?;
            self.region = Some(region);
            // 非顺序输入仍可复用旧导入协议。正常制作按区域连续发送。
            if self.dir.join(region_file(region)).try_exists()? {
                let old = region::Region::open(&self.dir, region)?;
                for (i, column) in self.columns.iter_mut().enumerate() {
                    if let Some(bytes) = old.column(i)? {
                        column.extend_from_slice(bytes);
                    }
                }
            }
        }
        if !self.columns[i].is_empty() {
            return Err(bad("重复的区块柱"));
        }
        self.columns[i] = recipe::encode(indices, templates);
        Ok(())
    }

    fn flush_region(&mut self) -> Result<(), SaveError> {
        if let Some(region) = self.region.take() {
            let bytes = region::encode(region, &self.columns);
            crate::backup::write_atomic(&self.dir.join(region_file(region)), &bytes)?;
            self.columns.iter_mut().for_each(Vec::clear);
        }
        Ok(())
    }

    /// 刷完最后的区域与目录项，之后允许提交引用这些配方的元数据。
    pub fn finish(mut self) -> Result<(), SaveError> {
        self.flush_region()?;
        DirIo::new(self.dir)?.fsync_dir()
    }
}
