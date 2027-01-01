//! 合并相邻槽位的记录，缓冲保留旧内容直到区块记录和格数据都排入提交队列。
use super::upload::changed_span;

const SLOT_WORDS: usize = 8;
type SlotRecord = [i32; SLOT_WORDS];
const GROUP: usize = u64::BITS as usize;

pub(super) const EMPTY: SlotRecord = [i32::MAX, i32::MAX, i32::MAX, 0, 0, 0, 0, 0];

pub(super) fn record([x, y, z]: [i32; 3], filled: i32, mask: u64, waiting: bool) -> SlotRecord {
    [
        x,
        y,
        z,
        filled,
        mask as i32,
        (mask >> 32) as i32,
        i32::from(waiting),
        // 新缓冲全零，不能把尚未写过的 0 号槽位误认成原点处已知的空气。
        i32::from(!waiting && x != i32::MAX),
    ]
}

pub(super) struct SlotUploads {
    next: Vec<SlotRecord>,
    sent: Vec<SlotRecord>,
    dirty: Vec<u64>,
    changed: Vec<usize>,
}

#[cfg(test)]
impl Default for SlotUploads {
    fn default() -> Self {
        Self::new(super::SLOTS as usize)
    }
}

impl SlotUploads {
    pub(super) fn new(count: usize) -> Self {
        Self {
            next: vec![[0; SLOT_WORDS]; count],
            sent: vec![[0; SLOT_WORDS]; count],
            dirty: vec![0; count.div_ceil(GROUP)],
            changed: Vec::new(),
        }
    }

    pub(super) fn get(&self, at: usize) -> SlotRecord {
        self.next[at]
    }

    pub(super) fn update(&mut self, at: usize, record: SlotRecord) {
        self.next[at] = record;
        let bit = 1u64 << (at % GROUP);
        let group = &mut self.dirty[at / GROUP];
        if record == self.sent[at] {
            *group &= !bit;
        } else {
            if *group == 0 {
                self.changed.push(at / GROUP);
            }
            *group |= bit;
        }
    }

    pub(super) fn flush(&mut self, mut send: impl FnMut(usize, &[i32])) {
        let mut run = None;
        self.changed.sort_unstable();
        for i in 0..self.changed.len() {
            let group = self.changed[i];
            let mut dirty = self.dirty[group];
            while dirty != 0 {
                let slot = group * GROUP + dirty.trailing_zeros() as usize;
                dirty &= dirty - 1;
                match run {
                    Some((first, last)) if last + 1 != slot => {
                        self.send_run(first, last, &mut send);
                        run = Some((slot, slot));
                    }
                    Some((first, _)) => run = Some((first, slot)),
                    None => run = Some((slot, slot)),
                }
            }
            self.dirty[group] = 0;
        }
        self.changed.clear();
        if let Some((first, last)) = run {
            self.send_run(first, last, &mut send);
        }
    }

    fn send_run(&mut self, first: usize, last: usize, send: &mut impl FnMut(usize, &[i32])) {
        let sent = self.sent[first..=last].as_flattened_mut();
        let next = self.next[first..=last].as_flattened();
        let diff = changed_span(sent, next).expect("当前记录和已写入的记录不同");
        send(first * SLOT_WORDS + diff.start, &next[diff.clone()]);
        sent[diff.clone()].copy_from_slice(&next[diff]);
    }
}
