use glass_bench::core::SizeClass;
use glass_bench::widgets::{Align, Id, Query, Responses, Space, Tree};

use crate::account_screen::AccountScreen;

pub const ACCOUNT_TAB: usize = 3;

pub const TAB_NAMES: [&str; 4] = ["Live", "Video", "Clips", "You"];
pub const PLACEHOLDER_CARDS: usize = 12;
pub const THUMB_HEIGHT_DP: f32 = 150.0;
pub const RAIL_WIDTH_DP: f32 = 208.0;

pub fn top_bar() -> Id {
    Id::new("top-bar")
}

pub fn search() -> Id {
    Id::new("search")
}

pub fn menu() -> Id {
    Id::new("menu")
}

pub fn list() -> Id {
    Id::new("list")
}

pub fn nav() -> Id {
    Id::new("nav")
}

pub fn tab(i: usize) -> Id {
    Id::new("tab").index(i as u32)
}

pub fn thumb(i: usize) -> Id {
    card(i).child("thumb")
}

pub fn card(i: usize) -> Id {
    Id::new("card").index(i as u32)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Shell {
    pub tab: usize,
}

impl Shell {
    pub fn apply(&mut self, r: &Responses) {
        for i in 0..TAB_NAMES.len() {
            if r.clicked(tab(i)) {
                self.tab = i;
            }
        }
        if r.changed(nav()) {
            self.tab = (r.index(nav()) as usize).min(TAB_NAMES.len() - 1);
        }
    }

    pub fn build(
        &mut self,
        t: &mut Tree,
        r: &Responses,
        q: &Query,
        class: SizeClass,
        account: &mut AccountScreen,
    ) {
        self.apply(r);
        if class.side_nav() {
            t.row().align_self(Align::Stretch, Align::Stretch);
            self.rail(t);
            self.main(t, r, q, class, account);
            t.end();
        } else {
            t.col().align_self(Align::Stretch, Align::Stretch);
            self.main(t, r, q, class, account);
            self.bottom_nav(t);
            t.end();
        }
    }

    fn main(
        &self,
        t: &mut Tree,
        r: &Responses,
        q: &Query,
        class: SizeClass,
        account: &mut AccountScreen,
    ) {
        t.col().expand().align(Align::Stretch);
        self.top_bar(t, class);
        if self.tab == ACCOUNT_TAB {
            account.build(t, r, q, class);
            t.end();
            return;
        }
        t.scroll(list()).expand();
        t.col().pad(Space::Md).align(Align::Stretch);
        t.grid(class.columns() as u32).gap(Space::Md);
        for i in 0..PLACEHOLDER_CARDS {
            t.card(card(i)).gap(Space::Sm).align(Align::Stretch);
            t.custom(thumb(i), 0.0, THUMB_HEIGHT_DP).w(-1.0);
            t.label(&format!("Placeholder stream {}", i + 1));
            t.label("Host name").dim();
            t.end();
        }
        t.end();
        t.end();
        t.end();
        t.end();
    }

    fn top_bar(&self, t: &mut Tree, class: SizeClass) {
        t.row()
            .id(top_bar())
            .pad(Space::Sm)
            .gap(Space::Sm)
            .align(Align::Center);
        t.label("zap.stream").text_size(20.0).expand();
        if matches!(class, SizeClass::Medium | SizeClass::Expanded) {
            t.button(menu(), "Menu");
        }
        t.button(search(), "Search");
        t.end();
    }

    fn bottom_nav(&self, t: &mut Tree) {
        t.row().pad(Space::Sm);
        t.segmented(nav(), &TAB_NAMES.join("\n"), self.tab).expand();
        t.end();
    }

    fn rail(&self, t: &mut Tree) {
        t.col()
            .id(nav())
            .w(RAIL_WIDTH_DP)
            .pad(Space::Sm)
            .gap(Space::Sm)
            .align(Align::Stretch);
        for (i, name) in TAB_NAMES.iter().enumerate() {
            t.button(tab(i), name).selected(self.tab == i);
        }
        t.end();
    }
}
