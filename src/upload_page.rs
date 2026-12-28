use glass_bench::core::flow::Justify;
use glass_bench::widgets::{Align, Id, Query, Responses, Tree};

use crate::chat::picture_of;
use crate::dialog;
use crate::home::{has_side, side_width_dp};
use crate::screen::{View, list};

const CONTENT_DP: f32 = 1200.0;
const MAIN_DP: f32 = 826.0;
const CARD_DP: f32 = 350.0;
const PAD_DP: f32 = 16.0;
const CARD_PAD_DP: f32 = 20.0;
const VIDEO_RATIO: f32 = 16.0 / 9.0;
const ABOUT_ROWS: u32 = 2;
const TITLE_MIN_CHARS: usize = 5;
const TITLE_MAX_CHARS: usize = 50;
const SERVERS_TALLEST_DP: f32 = 300.0;

fn sideways() -> Id {
    Id::new("upload-sideways")
}

pub fn manage() -> Id {
    Id::new("upload-manage")
}

pub fn clear() -> Id {
    Id::new("upload-clear")
}

pub fn servers_dialog() -> Id {
    Id::new("upload-servers")
}

pub fn servers_close() -> Id {
    Id::new("upload-servers-close")
}

fn servers_scroll() -> Id {
    Id::new("upload-servers-scroll")
}

fn server_field() -> Id {
    Id::new("upload-server")
}

pub fn disabled_controls() -> [Id; 7] {
    [
        Id::new("upload-video"),
        Id::new("upload-file"),
        Id::new("upload-thumbnail"),
        Id::new("upload-generate"),
        Id::new("upload-publish"),
        Id::new("upload-server-add"),
        Id::new("upload-server-remove"),
    ]
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UploadState {
    pub servers: bool,
    draft: u32,
}

impl UploadState {
    pub fn title_field(&self) -> Id {
        Id::new("upload-title").index(self.draft)
    }

    pub fn about_field(&self) -> Id {
        Id::new("upload-about").index(self.draft)
    }

    pub fn apply(&mut self, r: &Responses) {
        if r.clicked(manage()) {
            self.servers = true;
        }
        if r.clicked(servers_close()) || r.cancelled(servers_dialog()) {
            self.servers = false;
        }
        if r.clicked(clear()) {
            self.draft += 1;
        }
    }
}

pub fn problems(title: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars = title.chars().count();
    if chars > TITLE_MAX_CHARS {
        out.push(format!(
            "Your title is very long, please make sure its less than {TITLE_MAX_CHARS} chars."
        ));
    }
    if chars < TITLE_MIN_CHARS {
        out.push("Your title is too short".to_string());
    }
    out.extend(
        [
            "Please upload at least 1 video",
            "Please add a thumbnail",
            "No duration provided, please try another upload server.",
        ]
        .map(str::to_string),
    );
    out.iter()
        .enumerate()
        .map(|(i, p)| format!("#{}: {p}", i + 1))
        .collect()
}

fn servers() -> [&'static str; 1] {
    [crate::media::DEFAULT_SERVER]
}

struct Page<'a> {
    view: &'a View,
    state: &'a UploadState,
    viewer: Option<&'a str>,
    title: &'a str,
    desk: bool,
}

pub fn build(t: &mut Tree, q: &Query, view: &View, viewer: Option<&str>, state: &UploadState) {
    let width = view.size_dp.0;
    let desk = has_side(width);
    let page = Page {
        view,
        state,
        viewer,
        title: q.field_text(state.title_field()),
        desk,
    };
    t.scroll(list()).part("page_scroll").expand();
    if desk {
        let room = width - side_width_dp(width);
        if room >= CONTENT_DP {
            t.row().align(Align::Start).justify(Justify::Center);
        } else {
            t.scroll_x(sideways()).w(room).align(Align::Start);
        }
        t.row()
            .part("upload_columns")
            .w(CONTENT_DP)
            .align(Align::Start);
        t.col().part("upload_column").w(MAIN_DP);
        page.main(t, MAIN_DP);
        t.end();
        t.col().part("upload_column").w(CARD_DP);
        page.side(t, CARD_DP);
        t.end();
        t.end();
        t.end();
    } else {
        let room = width - PAD_DP * 2.0;
        t.col().part("upload_narrow");
        page.main(t, room);
        page.side(t, room);
        t.end();
    }
    t.end();
}

impl Page<'_> {
    fn main(&self, t: &mut Tree, width: f32) {
        let [video, file, ..] = disabled_controls();
        t.row()
            .part("upload_bar")
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .named("servers");
        let count = format!("Uploading to {} servers", servers().len());
        t.text("upload_text", &count).shrinks();
        self.pill(
            t,
            "upload_manage",
            manage(),
            "Manage Servers",
            "servers.button",
        );
        t.end();

        t.row()
            .part("upload_drop")
            .h(width / VIDEO_RATIO)
            .align(Align::Center)
            .justify(Justify::Center)
            .named("drop");
        self.choice(t, video, Some("upload"), "Upload Video", 0);
        t.text("upload_text", "or");
        self.choice(t, file, None, "Choose file.", 1);
        t.end();

        t.col().part("upload_fields").align(Align::Stretch);
        t.col()
            .part("upload_name")
            .align(Align::Stretch)
            .named("name");
        t.field(self.state.title_field(), "Untitled")
            .part("upload_name_field")
            .surface_none()
            .h(28.0);
        t.end();
        self.author(t);
        t.col()
            .part("upload_about")
            .align(Align::Stretch)
            .named("about");
        t.field(self.state.about_field(), "Description..")
            .part("upload_about_field")
            .surface_none()
            .multiline(ABOUT_ROWS);
        t.end();
        t.end();

        t.col().align(Align::Stretch);
        for (i, problem) in problems(self.title).iter().enumerate() {
            t.text("upload_problem", problem)
                .named(&format!("problem.{i}"));
        }
        t.end();
    }

    fn author(&self, t: &mut Tree) {
        t.row()
            .part("upload_author")
            .align(Align::Center)
            .named("author");
        let viewer = self.viewer.unwrap_or_default();
        let face = picture_of(self.view.social.people.get(viewer), viewer);
        t.picture("upload_face", Some(&face));
        if !viewer.is_empty() {
            let name = self.view.social.name(viewer);
            t.text("upload_author_name", &name)
                .shrinks()
                .named("author.text");
        }
        t.end();
    }

    fn side(&self, t: &mut Tree, width: f32) {
        let [_, _, upload, generate, publish, ..] = disabled_controls();
        t.col()
            .part("upload_card")
            .align(Align::Stretch)
            .named("side");
        t.text("upload_card_title", "Thumbnail").named("side.title");
        t.col()
            .part("upload_thumb")
            .h((width - CARD_PAD_DP * 2.0) / VIDEO_RATIO)
            .named("side.drop");
        t.end();
        t.row().part("upload_actions").align(Align::Center);
        for (i, (id, icon, label)) in [
            (upload, "upload", "Upload"),
            (generate, "repost", "Generate"),
        ]
        .into_iter()
        .enumerate()
        {
            let part = self.sized("upload_neutral", "upload_neutral_small");
            t.row()
                .part(part)
                .id(id)
                .disabled(true)
                .align(Align::Center)
                .named(&format!("button.{i}"));
            t.svg("upload_icon", icon);
            t.text(&format!("{part}_text"), label)
                .named(&format!("button.{i}.text"));
            t.end();
        }
        t.end();
        t.end();

        t.col().part("upload_submit").align(Align::Stretch);
        self.wide(t, "upload_publish", publish, "Publish", true);
        self.wide(t, "upload_clear", clear(), "Clear Draft", false);
        t.end();
    }

    fn sized(&self, desk: &'static str, small: &'static str) -> &'static str {
        if self.desk { desk } else { small }
    }

    fn pill(&self, t: &mut Tree, part: &str, id: Id, label: &str, name: &str) {
        let part = if self.desk {
            part.to_string()
        } else {
            format!("{part}_small")
        };
        t.row()
            .part(&part)
            .id(id)
            .focusable()
            .align(Align::Center)
            .named(name);
        t.text(&format!("{part}_text"), label)
            .named(&format!("{name}.text"));
        t.end();
    }

    fn choice(&self, t: &mut Tree, id: Id, icon: Option<&str>, label: &str, i: usize) {
        t.row()
            .part("upload_choice")
            .id(id)
            .disabled(true)
            .align(Align::Center)
            .named(&format!("drop.button.{i}"));
        if let Some(icon) = icon {
            t.svg("upload_icon", icon);
        }
        t.text("upload_text", label)
            .named(&format!("drop.button.{i}.text"));
        t.end();
    }

    fn wide(&self, t: &mut Tree, part: &str, id: Id, label: &str, off: bool) {
        let part = if self.desk {
            part.to_string()
        } else {
            format!("{part}_small")
        };
        let row = t
            .row()
            .part(&part)
            .id(id)
            .align(Align::Center)
            .justify(Justify::Center);
        if off {
            row.disabled(true).named("submit");
            t.text(&format!("{part}_text"), label).named("submit.text");
        } else {
            row.focusable();
            t.text(&format!("{part}_text"), label);
        }
        t.end();
    }
}

pub fn dialog(t: &mut Tree, state: &UploadState) {
    if !state.servers {
        return;
    }
    let [.., add, remove] = disabled_controls();
    let desk = has_side(t.width);
    let frame = dialog::Modal {
        id: servers_dialog(),
        kind: dialog::Kind::Closable(servers_close()),
        scroll: servers_scroll(),
        panel: "dialog_panel_tight",
        sheet: "dialog_sheet_tight",
        width_dp: dialog::WIDTH_DP,
        tallest_dp: SERVERS_TALLEST_DP,
    };
    dialog::modal(t, frame, |t| {
        dialog::title(t, "dialog_title_text", "Media Server List", None);
        for server in servers() {
            t.row()
                .part("upload_server")
                .align(Align::Center)
                .justify(Justify::SpaceBetween)
                .named("dialog.row");
            t.text("upload_text", server).shrinks();
            t.row()
                .part("upload_remove")
                .id(remove)
                .disabled(true)
                .named("dialog.action.1");
            t.svg("upload_remove_icon", "x");
            t.end();
            t.end();
        }
        t.text("upload_heading", "Add server");
        t.row().part("upload_add_row").align(Align::Stretch);
        t.col()
            .part("upload_server_box")
            .flex(1.0)
            .align(Align::Stretch)
            .named("dialog.input");
        t.field(server_field(), "https://my-media-server.com")
            .part("upload_about_field")
            .surface_none()
            .h(24.0);
        t.end();
        let part = if desk {
            "upload_add"
        } else {
            "upload_add_small"
        };
        t.row()
            .part(part)
            .id(add)
            .disabled(true)
            .align(Align::Center)
            .named("dialog.action.2");
        t.text(&format!("{part}_text"), "Add")
            .named("dialog.action.2.text");
        t.end();
        t.end();
        t.text("upload_heading", "Suggested Servers");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_outside_the_limits_is_a_numbered_problem() {
        assert_eq!(problems("")[0], "#1: Your title is too short");
        assert_eq!(problems("").len(), 4);
        assert_eq!(problems("hello")[0], "#1: Please upload at least 1 video");
        let long = "a".repeat(TITLE_MAX_CHARS + 1);
        assert!(problems(&long)[0].contains("very long"));
        assert_eq!(problems(&long[1..]).len(), 3);
    }
}
