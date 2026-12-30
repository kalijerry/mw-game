use mw_scene::voxel::parts::PartFrame;

#[derive(Default)]
pub(in crate::voxel) struct Parts {
    pose: PartFrame,
    pub revision: u64,
}

impl Parts {
    pub fn shapes_changed(&mut self) {
        self.pose.clear();
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn clear(&mut self) {
        if !self.pose.is_empty() {
            self.pose.clear();
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn set_pose(&mut self, frame: &PartFrame) {
        if self.pose.runs != frame.runs || self.pose.instances != frame.instances {
            self.pose.clone_from(frame);
            self.revision = self.revision.wrapping_add(1);
        }
    }
}
