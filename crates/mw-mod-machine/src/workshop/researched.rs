//! 研究解锁的配方在工场里的开关：哪些编号要研究，哪些已经研究完成。
use super::{choices::Choices, Workshop};
use mw_items::RecipeRegistry;
use std::{collections::BTreeSet, sync::Arc};

pub(super) struct Research {
    /// 研究配方的编号与机器里的配方号。
    ids: Vec<(String, u32)>,
    open: Arc<BTreeSet<u32>>,
}

impl Research {
    /// `labs` 是带流体的研究配方，它们不在物品配方表里。
    pub(super) fn new<'a>(
        recipes: &RecipeRegistry,
        labs: impl IntoIterator<Item = &'a (String, u32)>,
    ) -> Self {
        let names: BTreeSet<String> = mw_content::shard_items::research_recipe_ids()
            .into_iter()
            .collect();
        let ids = recipes
            .all()
            .iter()
            .enumerate()
            .filter(|(_, r)| names.contains(&r.id))
            .map(|(i, r)| (r.id.clone(), i as u32))
            .chain(labs.into_iter().cloned())
            .collect();
        Self {
            ids,
            open: Arc::default(),
        }
    }

    pub(super) fn all(&self) -> BTreeSet<u32> {
        self.ids.iter().map(|&(_, i)| i).collect()
    }

    pub(super) fn open(&self) -> &BTreeSet<u32> {
        &self.open
    }
}

pub(super) fn selector(
    choices: &Arc<Choices>,
    research: &Research,
) -> Arc<mw_machine::OrderSelector> {
    let (choices, open) = (choices.clone(), research.open.clone());
    Arc::new(move |_, machine| choices.order(machine, &open))
}

impl Workshop {
    /// 按研究进度开放研究配方：`done` 是已解锁的配方编号（研究表里 `recipe.` 后面那一段）。
    /// 不在其中的研究配方机器不做、窗口不列、也不能指定；其余配方不受影响。
    pub fn set_researched<'a>(&mut self, done: impl IntoIterator<Item = &'a str>) {
        let done: BTreeSet<&str> = done.into_iter().collect();
        let open: BTreeSet<u32> = self
            .research
            .ids
            .iter()
            .filter(|(id, _)| done.contains(id.as_str()))
            .map(|&(_, i)| i)
            .collect();
        if *self.research.open != open {
            self.research.open = Arc::new(open);
            self.selector = selector(&self.choices, &self.research);
        }
    }
}
