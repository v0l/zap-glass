use glasswork::core::nav::{NavStack, ScreenState};
use glasswork::core::scroll::ScrollSnapshot;

use crate::screen::Page;

pub fn visit(nav: &mut NavStack<Page>, page: &Page, scrolled: f32) {
    if nav.current() == page {
        return;
    }
    nav.remember(ScreenState {
        scroll: Some(ScrollSnapshot { offset: scrolled }),
        ..nav.current_state()
    });
    if matches!(page, Page::Home | Page::Streams) {
        nav.reset_to_root();
        if nav.current() != page {
            nav.replace(page.clone());
        }
    } else {
        nav.push(page.clone());
    }
    nav.drain_events();
    tracing::info!(page = page.name(), depth = nav.depth(), "page opened");
}

pub fn turn(nav: &mut NavStack<Page>, page: &Page) {
    nav.replace(page.clone());
    nav.drain_events();
}

pub fn left_at(nav: &NavStack<Page>) -> f32 {
    nav.current_state().scroll.map_or(0.0, |s| s.offset)
}

pub fn start(page: &Page) -> NavStack<Page> {
    let mut nav = NavStack::new(Page::Home);
    visit(&mut nav, page, 0.0);
    nav
}
