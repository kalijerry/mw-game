//! 从 `build_tool` 拆出：`paste_here`、`apply_to_selection`、`paste_remote` 等。

use super::*;

impl VoxelGame {
    pub(super) fn paste_here(
        &mut self,
        survival: Option<&mut Survival<'_>>,
        notes: &mut Vec<String>,
    ) {
        if self.build.pasting.is_some() {
            return note(notes, "play.build.still_pasting");
        }
        let Some(bp) = self.build.blueprint.take() else {
            return note(notes, "play.build.no_blueprint");
        };
        #[cfg(feature = "factory")]
        if self.remote_edits.is_some() {
            self.paste_remote(bp, survival, notes);
            return;
        }
        match self.build.place_at {
            Some(at) => {
                self.build.pasting = Some(PasteJob::new(&bp, at, &*self.registry));
                // 小的当帧就放完，大的第一批放出去后提示正在放。
                self.step_paste(survival, notes);
                if self.build.pasting.is_some() {
                    note(notes, "play.build.pasting");
                }
            }
            None => note(notes, "play.build.no_target"),
        }
        self.build.blueprint = Some(bp);
    }

    #[cfg(feature = "factory")]
    pub(super) fn apply_to_selection(&mut self, notes: &mut Vec<String>) {
        let Some((a, b)) = self.selected() else {
            return note(notes, "play.build.need_corners");
        };
        let lines: Vec<String> = if let Some((choice, faces)) = self.copied_recipe {
            vec![
                mw_factory_host::recipe_item(choice),
                mw_factory_host::faces_item(faces),
            ]
        } else if let Some((id, pulse)) = self.copied_crafter.clone() {
            vec![crate::remote::crafter_item(&id, pulse)]
        } else {
            return note(notes, "play.build.no_recipe");
        };
        if blueprint_api::cell_count(a, b) > blueprint_api::MAX_BLUEPRINT_CELLS {
            return note(notes, "play.build.too_big");
        }
        let count = self.queue_remote_setup(a, b, &lines).to_string();
        notes.push(crate::i18n::tr_args(
            "play.build.queued_setup",
            &[("count", &count)],
        ));
    }

    #[cfg(feature = "factory")]
    pub(super) fn paste_remote(
        &mut self,
        bp: Blueprint,
        survival: Option<&mut Survival<'_>>,
        notes: &mut Vec<String>,
    ) {
        if self.still_reading() {
            note(notes, "play.build.reading");
        } else if let Some(at) = self.build.place_at {
            let (queued, skipped, missing) = self.queue_remote_paste(&bp, at, survival.as_deref());
            notes.push(crate::i18n::tr_args(
                "play.build.queued",
                &[
                    ("count", &queued.to_string()),
                    ("skipped", &skipped.to_string()),
                ],
            ));
            missing_note(&missing, notes);
        } else {
            note(notes, "play.build.no_target");
        }
        self.build.blueprint = Some(bp);
    }

    #[cfg(not(feature = "factory"))]
    pub(super) fn apply_to_selection(&mut self, notes: &mut Vec<String>) {
        note(notes, "play.build.no_recipe");
    }
}
