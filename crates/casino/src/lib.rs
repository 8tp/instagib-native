//! The games hall: seven games for coins.

use aim_ui::prelude::*;
use ig_shell::{Cx, Page, Pages};

#[derive(Default)]
pub struct Casino {}

impl Pages for Casino {
    fn has(&self, _page: Page) -> bool {
        false
    }

    fn view(&mut self, _page: Page, _ui: &mut Ui, _cx: &mut Cx) {}
}
