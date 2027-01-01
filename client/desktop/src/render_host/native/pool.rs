//! 显存以 32 位字寻址。回收在提交队列中排在旧读之后，同批重复写只保留最后一次。
use super::abi::Patch;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Block {
    pub start: u32,
    pub len: u32,
}

#[derive(Default)]
pub(super) struct Pool {
    end: u32,
    free: BTreeMap<u32, u32>,
    sizes: BTreeSet<(u32, u32)>,
    pending: BTreeMap<u32, Vec<u32>>,
}

impl Pool {
    fn add(&mut self, start: u32, len: u32) {
        if len > 0 {
            self.free.insert(start, len);
            self.sizes.insert((len, start));
        }
    }
    fn remove(&mut self, start: u32, len: u32) {
        self.free.remove(&start);
        self.sizes.remove(&(len, start));
    }

    pub fn release(&mut self, b: Block) {
        let Block { mut start, mut len } = b;
        if len == 0 {
            return;
        }
        self.pending.remove(&start);
        if let Some((&s, &n)) = self.free.range(..start).next_back() {
            if s + n == start {
                self.remove(s, n);
                start = s;
                len += n;
            }
        }
        if let Some(&n) = self.free.get(&(start + len)) {
            self.remove(start + len, n);
            len += n;
        }
        if start + len == self.end {
            self.end = start;
        } else {
            self.add(start, len);
        }
    }

    pub fn allocate(&mut self, size: usize) -> Block {
        assert!(size <= (u32::MAX / 4) as usize);
        let len = size as u32;
        if len == 0 {
            return Block::default();
        }
        let start = if let Some(&(n, s)) = self.sizes.range((len, 0)..).next() {
            self.remove(s, n);
            self.add(s + len, n - len);
            s
        } else {
            let s = self.end;
            self.end = s
                .checked_add(len)
                .filter(|n| *n <= u32::MAX / 4)
                .expect("超出本机渲染池寻址范围");
            s
        };
        Block { start, len }
    }
    pub fn store(&mut self, data: Vec<u32>) -> Block {
        let block = self.allocate(data.len());
        self.replace(block, data);
        block
    }
    pub fn replace(&mut self, b: Block, data: Vec<u32>) {
        assert_eq!(data.len(), b.len as usize);
        if b.len != 0 {
            self.pending.insert(b.start, data);
        }
    }
    pub fn patches<'a>(&'a self, pool: u32, out: &mut Vec<Patch<'a>>) {
        out.extend(self.pending.iter().map(|(&s, d)| Patch::new(pool, s, d)));
    }
    pub fn clear_pending(&mut self) {
        self.pending.clear();
    }
    #[cfg(test)]
    pub fn bytes(&self) -> u64 {
        self.pending.values().map(|w| w.len() as u64 * 4).sum()
    }
}

pub(super) fn words(data: &[u8]) -> impl Iterator<Item = u32> + '_ {
    let (chunks, rest) = data.as_chunks::<4>();
    assert!(rest.is_empty());
    chunks.iter().copied().map(u32::from_le_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coalesce_and_cancel_before_submission() {
        let mut p = Pool::default();
        let a = p.store(vec![0; 32]);
        let b = p.store(vec![0; 24]);
        let c = p.store(vec![0; 16]);
        p.release(a);
        p.release(b);
        assert_eq!(p.bytes(), 64);
        let d = p.store(vec![1; 48]);
        assert_eq!(d.start, 0);
        p.release(c);
        p.release(d);
        assert_eq!(p.end, 0);
        assert!(p.sizes.is_empty());
    }
}
