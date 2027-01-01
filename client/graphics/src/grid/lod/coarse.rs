//! 每槽最多上传 192 字节。掩码保守覆盖每个非空 2³ 子砖，薄墙不会在远景消失。
//! 只在实际写过的物理槽位保留比较副本。换槽后首尾相同的字仍可复用。
use super::{GridRange, VoxelGrid, WORDS};
use crate::grid::{
    occupied,
    slots::{record, EMPTY},
    upload::changed_span,
    CELLS, LAMP_ONLY, SHAPED,
};
use wgpu::Queue;

type Page = [u32; WORDS];
const ZERO: Page = [0; WORDS];

pub(in crate::grid) struct Coarse {
    first: usize,
    sent: Vec<Option<Box<Page>>>,
}

impl Coarse {
    pub(in crate::grid) fn new(range: GridRange, bytes: u64) -> Option<Self> {
        (range.outer != 0).then(|| Self {
            first: (bytes / 4) as usize - range.far() * WORDS,
            sent: vec![None; range.far()],
        })
    }

    fn update(&mut self, index: usize, next: &Page, send: impl FnOnce(usize, &[u32])) {
        let cache = &mut self.sent[index];
        let before = cache.as_deref().unwrap_or(&ZERO);
        if let Some(diff) = changed_span(before, next) {
            send(self.first + index * WORDS + diff.start, &next[diff]);
            **cache.get_or_insert_with(|| Box::new(ZERO)) = *next;
        }
    }
}

// 取首个实心材质，固定遍历顺序，不依赖相机位置。灯具小盒不扩大成整墙。
// 其余空隙取本区块最大的天光和方块光，供反射外侧和探针取样。
pub(super) fn reduce(cells: &[u32; CELLS]) -> (Page, u64, u32) {
    let mut page = ZERO;
    let mut mask = 0u64;
    let (mut sky, mut block) = (0, 0);
    for (i, &cell) in cells.iter().enumerate() {
        sky = sky.max(cell & 0xf0000);
        block = block.max(cell & 0xf00000);
        if !occupied(cell) || cell & SHAPED == LAMP_ONLY {
            continue;
        }
        let (x, z, y) = (i & 15, (i >> 4) & 15, i >> 8);
        let brick = (x >> 2) + (z & 12) + ((y & 12) << 2);
        let sub = ((x & 2) >> 1) + (z & 2) + ((y & 2) << 1);
        if mask & (1 << brick) == 0 {
            page[brick / 2] |= (cell & 0xffff) << ((brick & 1) * 16);
            mask |= 1 << brick;
        }
        page[32 + brick / 4] |= 1 << ((brick & 3) * 8 + sub);
    }
    (page, mask, sky | block)
}

impl VoxelGrid {
    pub(in crate::grid) fn set_coarse(
        &mut self,
        queue: &Queue,
        chunk: [i32; 3],
        cells: &[u32; CELLS],
    ) {
        let Some(coarse) = self.coarse.as_mut() else {
            return;
        };
        let index = self.range.distant(chunk);
        let (page, mask, light) = reduce(cells);
        // 负数标识粗砖并直接给出起始字下标。空区块不用清格数据，读者只看槽位。
        let mut base = 0;
        if mask != 0 {
            base = -((coarse.first + index * WORDS) as i32);
            coarse.update(index, &page, |first, words| {
                self.uploads.stats.write(queue, &self.cells, first, words);
            });
        }
        let mut slot = record(chunk, base, mask, false);
        slot[7] |= light as i32;
        self.uploads.slots.update(self.range.near() + index, slot);
    }

    // 同一块从远景升入近景时，不覆盖已经就绪的粗砖。
    pub(in crate::grid) fn expect_coarse(&mut self, chunk: [i32; 3]) {
        if self.coarse.is_none() {
            return;
        }
        let at = self.range.near() + self.range.distant(chunk);
        let prev = self.uploads.slots.get(at);
        if prev[..3] != chunk || prev[7] == 0 {
            self.uploads.slots.update(at, record(chunk, 0, 0, true));
        }
    }

    pub(in crate::grid) fn remove_coarse(&mut self, chunk: [i32; 3]) -> bool {
        if self.coarse.is_none() {
            return false;
        }
        let at = self.range.near() + self.range.distant(chunk);
        if self.uploads.slots.get(at)[..3] != chunk {
            return false;
        }
        self.uploads.slots.update(at, EMPTY);
        true
    }
}
