//! 内容一样的配方倒排表在进程里只留一份：进程内服务每个维度各装一座工场，
//! 表有几兆，建好之后只读。建完再比对，不必猜哪些输入决定内容。

use super::choices::Choices;
use std::sync::{Arc, Mutex, PoisonError, Weak};

static KEPT: Mutex<Vec<Weak<Choices>>> = Mutex::new(Vec::new());

/// 已有一样的就交出那一份，否则记下这一份。只拿弱引用。
pub(super) fn shared(choices: Choices) -> Arc<Choices> {
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    kept.retain(|k| k.strong_count() > 0);
    if let Some(same) = kept
        .iter()
        .filter_map(Weak::upgrade)
        .find(|k| **k == choices)
    {
        return same;
    }
    let choices = Arc::new(choices);
    kept.push(Arc::downgrade(&choices));
    choices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_tables_are_kept_once() {
        let first = shared(Choices::default());
        let second = shared(Choices::default());
        assert!(Arc::ptr_eq(&first, &second));
    }
}
