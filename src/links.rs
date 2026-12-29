use std::cell::RefCell;

use glass_bench::widgets::{Id, Responses};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Profile(String),
    Url(String),
}

impl Target {
    pub fn web(url: &str) -> Option<Target> {
        let scheme = url.split_once("://")?.0;
        (scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
            .then(|| Target::Url(url.to_string()))
    }

    pub fn id(&self) -> Id {
        match self {
            Target::Profile(key) => Id::new("link-profile").child(key),
            Target::Url(url) => Id::new("link-url").child(url),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Links(RefCell<Vec<(Id, Target)>>);

impl Links {
    pub fn add(&self, target: Target) -> Id {
        let id = target.id();
        let mut shown = self.0.borrow_mut();
        if !shown.iter().any(|(i, _)| *i == id) {
            shown.push((id, target));
        }
        id
    }

    pub fn take_clicked(&self, r: &Responses) -> Option<Target> {
        self.0
            .take()
            .into_iter()
            .find(|(id, _)| r.clicked(*id))
            .map(|(_, target)| target)
    }
}
