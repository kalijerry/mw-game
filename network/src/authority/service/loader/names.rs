//! 载入器的方块名称表在进程里只留一份：各维度读的是同一份存档清单，建出来一模一样。

use anyhow::Result;
use mw_world::Registry;
use std::sync::{Arc, Mutex, PoisonError, Weak};

type Kept = (Vec<String>, Weak<Registry>);

static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

/// 按名称表顺序的只读方块表；名称表相同就交出同一份。
pub(super) fn registry(names: &[String]) -> Result<Arc<Registry>> {
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    kept.retain(|k| k.1.strong_count() > 0);
    if let Some(same) = kept
        .iter()
        .find(|k| k.0 == names)
        .and_then(|k| k.1.upgrade())
    {
        return Ok(same);
    }
    let made = Arc::new(crate::save_read::block_registry(
        names.iter().map(String::as_str),
    )?);
    kept.push((names.to_vec(), Arc::downgrade(&made)));
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_names_share_one_table() {
        let names = vec!["base:air".to_owned(), "base:stone".to_owned()];
        let (a, b) = (registry(&names).unwrap(), registry(&names).unwrap());
        assert!(Arc::ptr_eq(&a, &b));
        let other = registry(&names[..1]).unwrap();
        assert!(!Arc::ptr_eq(&a, &other));
    }
}
