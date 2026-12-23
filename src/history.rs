use glass_bench::core::nav::NavStack;

use crate::screen::Page;

pub fn visit(nav: &mut NavStack<Page>, page: &Page) {
    if nav.current() == page {
        return;
    }
    if matches!(page, Page::Home | Page::Streams) {
        nav.reset_to_root();
        nav.replace(page.clone());
    } else {
        nav.push(page.clone());
    }
    nav.drain_events();
    tracing::info!(page = page.name(), depth = nav.depth(), "page opened");
}

pub fn start(page: &Page) -> NavStack<Page> {
    let mut nav = NavStack::new(Page::Home);
    visit(&mut nav, page);
    nav
}
