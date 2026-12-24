//! 按编号从小到大排好的一列，跟着另一列同样排好的编号往前找。
use std::iter::Peekable;

pub(crate) struct ById<I: Iterator, F> {
    rest: Peekable<I>,
    id: F,
}

impl<I: Iterator, F: Fn(&I::Item) -> u64> ById<I, F> {
    /// `items` 必须按 `id` 从小到大。
    pub(crate) fn new(items: impl IntoIterator<IntoIter = I>, id: F) -> Self {
        Self {
            rest: items.into_iter().peekable(),
            id,
        }
    }

    /// 取编号正好是 `want` 的那个。每次的 `want` 都要比上次大。
    pub(crate) fn seek(&mut self, want: u64) -> Option<I::Item> {
        while self.rest.next_if(|v| (self.id)(v) < want).is_some() {}
        self.rest.next_if(|v| (self.id)(v) == want)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_exactly_the_ids_that_are_there() {
        let mut all = ById::new([1, 3, 4, 9], |v: &u64| *v);
        let found = [0, 1, 2, 4, 5, 9, 12].map(|want| all.seek(want));
        assert_eq!(found, [None, Some(1), None, Some(4), None, Some(9), None]);
    }
}
