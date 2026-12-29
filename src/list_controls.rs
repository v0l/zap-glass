use glasswork::widgets::{Align, Id, Query, Responses, Tree};

use crate::dashboard_editor::{options, select};
use crate::listing::{ListFilter, Sort, authors, topics};
use crate::screen::{Page, View};
use crate::{browse::Social, home};

const WIDE_DP: f32 = 190.0;
const MENU_DP: f32 = 220.0;
const MENU_SHARE: f32 = 0.45;
const PAGE_PAD_DP: f32 = 16.0;
const GAP_DP: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListMenu {
    Sort,
    Topic,
    Author,
}

impl ListMenu {
    pub const ALL: [ListMenu; 3] = [ListMenu::Sort, ListMenu::Topic, ListMenu::Author];

    fn name(self) -> &'static str {
        match self {
            ListMenu::Sort => "list.sort",
            ListMenu::Topic => "list.topic",
            ListMenu::Author => "list.author",
        }
    }

    fn choices(self, social: &Social, shorts: bool) -> Vec<(String, String)> {
        match self {
            ListMenu::Sort => Sort::ALL
                .iter()
                .map(|s| (String::new(), s.label().to_string()))
                .collect(),
            ListMenu::Topic => topics(social, shorts),
            ListMenu::Author => authors(social, shorts),
        }
    }
}

pub fn list_toggle() -> Id {
    Id::new("list-toggle")
}

pub fn list_select(menu: ListMenu) -> Id {
    Id::new("list-select").index(menu as u32)
}

pub fn list_menu() -> Id {
    Id::new("list-menu")
}

pub fn list_option(i: usize) -> Id {
    Id::new("list-option").index(i as u32)
}

pub fn list_search(shorts: bool) -> Id {
    Id::new("list-search").index(u32::from(shorts))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lists {
    pub videos: ListFilter,
    pub shorts: ListFilter,
    open: Option<(ListMenu, Vec<(String, String)>)>,
    tools: bool,
}

impl Lists {
    pub fn of(&self, shorts: bool) -> &ListFilter {
        if shorts { &self.shorts } else { &self.videos }
    }

    pub fn of_mut(&mut self, shorts: bool) -> &mut ListFilter {
        if shorts {
            &mut self.shorts
        } else {
            &mut self.videos
        }
    }

    pub fn open_tools(&mut self) {
        self.tools = true;
    }

    pub fn shows_tools(&self, shorts: bool) -> bool {
        let filter = self.of(shorts);
        let plain = ListFilter {
            all: filter.all,
            ..ListFilter::default()
        };
        self.tools || *filter != plain
    }

    pub fn apply(&mut self, r: &Responses, q: &Query, page: &Page, view: &View) {
        let shorts = match page {
            Page::Videos => false,
            Page::Shorts => true,
            _ => {
                self.open = None;
                return;
            }
        };
        if r.clicked(list_toggle()) {
            self.tools = !self.shows_tools(shorts);
            if !self.tools {
                let all = self.of(shorts).all;
                *self.of_mut(shorts) = ListFilter {
                    all,
                    ..ListFilter::default()
                };
                self.open = None;
            }
        }
        if r.changed(list_search(shorts)) {
            self.of_mut(shorts).search = q.field_text(list_search(shorts)).to_string();
        }
        for menu in ListMenu::ALL {
            if r.clicked(list_select(menu)) {
                let was = self.open.as_ref().is_some_and(|(m, _)| *m == menu);
                self.open = (!was).then(|| (menu, menu.choices(&view.social, shorts)));
            }
        }
        let picked = self.open.as_ref().and_then(|(menu, choices)| {
            let i = (0..choices.len()).find(|i| r.clicked(list_option(*i)))?;
            Some((*menu, i, choices[i].0.clone()))
        });
        if let Some((menu, i, value)) = picked {
            let filter = self.of_mut(shorts);
            match menu {
                ListMenu::Sort => filter.sort = Sort::ALL[i],
                ListMenu::Topic => filter.topic = value,
                ListMenu::Author => filter.author = value,
            }
            self.open = None;
        }
        if r.cancelled(list_menu()) {
            self.open = None;
        }
    }

    pub fn build(&self, t: &mut Tree, view: &View, shorts: bool) {
        if !self.shows_tools(shorts) {
            return;
        }
        let filter = self.of(shorts);
        let width = if home::has_side(view.size_dp.0) {
            WIDE_DP
        } else {
            ((view.size_dp.0 - 2.0 * PAGE_PAD_DP - GAP_DP) / 2.0).floor()
        };
        t.wrap().part("list_tools").align(Align::Center);
        for menu in ListMenu::ALL {
            let text = match menu {
                ListMenu::Sort => filter.sort.label().to_string(),
                ListMenu::Topic => filter.topic_label(),
                ListMenu::Author if filter.author.is_empty() => "Any author".to_string(),
                ListMenu::Author => view.social.name(&filter.author),
            };
            select(
                t,
                "list_select",
                list_select(menu),
                &text,
                menu.name(),
                Some(width),
            );
        }
        t.row().part("list_select").align(Align::Center).w(width);
        t.field(list_search(shorts), "Search")
            .part("page_search_field")
            .flex(1.0)
            .named("list.search");
        t.end();
        t.end();
        if let Some((menu, choices)) = &self.open {
            let labels: Vec<&str> = choices.iter().map(|c| c.1.as_str()).collect();
            let tall = (view.size_dp.1 * MENU_SHARE).floor();
            options(
                t,
                list_menu(),
                list_select(*menu),
                (MENU_DP, Some((Id::new("list-menu-scroll"), tall))),
                list_option,
                &labels,
                menu.name(),
            );
        }
    }
}
