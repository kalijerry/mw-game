//! 站点页绘制分发入口：按当前专题视图派发到 5 大专题或结构化通用基座（零发声）。

use super::model::SiteView;
use super::{bio, blueprint, console, essence, general, power, trade, SiteScreen};
use crate::draw::{DrawList, Rect};

impl SiteScreen {
    /// 绘制当前站点页到纯数据 `DrawList`（零发声）。
    pub fn draw(&self, out: &mut DrawList) {
        let tokens = out.look.tokens();
        out.fill(
            Rect::new(0.0, 0.0, self.full().0, self.full().1),
            tokens.bg_scrim,
        );
        match &self.view {
            SiteView::Power(v) => power::draw(self, v, out),
            SiteView::Blueprint(v) => blueprint::draw(self, v, out),
            SiteView::Bio(v) => bio::draw(self, v, out),
            SiteView::Essence(v) => essence::draw(self, v, out),
            SiteView::Trade(v) => trade::draw(self, v, out),
            SiteView::Console(v) => console::draw(self, v, out),
            SiteView::General(v) => general::draw(self, v, out),
        }
    }
}
