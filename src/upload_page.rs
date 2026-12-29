use std::sync::atomic::{AtomicU64, Ordering};

use glasswork::core::flow::Justify;
use glasswork::widgets::{Align, Id, Query, Responses, Tree};

use crate::chat::picture_of;
use crate::dialog;
use crate::home::{FILL, has_side, side_width_dp};
use crate::media::{self, DEFAULT_SERVER};
use crate::publish::{self, Blob, Role, Sent, Upload};
use crate::screen::{View, list};
use crate::upload_session::{UploadIntent, UploadNews};

const CONTENT_DP: f32 = 1200.0;
const MAIN_DP: f32 = 826.0;
const CARD_DP: f32 = 350.0;
const PAD_DP: f32 = 16.0;
const CARD_PAD_DP: f32 = 20.0;
const VIDEO_RATIO: f32 = 16.0 / 9.0;
const ABOUT_ROWS: u32 = 2;
const SERVERS_TALLEST_DP: f32 = 300.0;
const FILES_TALLEST_DP: f32 = 500.0;
const FILES_ACROSS: usize = 5;
const SUGGESTED: [&str; 1] = [DEFAULT_SERVER];

fn sideways() -> Id {
    Id::new("upload-sideways")
}

pub fn manage() -> Id {
    Id::new("upload-manage")
}

pub fn clear() -> Id {
    Id::new("upload-clear")
}

pub fn video() -> Id {
    Id::new("upload-video")
}

pub fn choose_file() -> Id {
    Id::new("upload-file")
}

pub fn thumbnail() -> Id {
    Id::new("upload-thumbnail")
}

pub fn generate() -> Id {
    Id::new("upload-generate")
}

pub fn publish_button() -> Id {
    Id::new("upload-publish")
}

pub fn drop_box() -> Id {
    Id::new("upload-drop")
}

pub fn delete(upload: u64) -> Id {
    Id::new("upload-delete").index(upload as u32)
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

pub fn server_add() -> Id {
    Id::new("upload-server-add")
}

pub fn server_remove(i: usize) -> Id {
    Id::new("upload-server-remove").index(i as u32)
}

pub fn suggested_add(i: usize) -> Id {
    Id::new("upload-server-suggested").index(i as u32)
}

pub fn files_dialog() -> Id {
    Id::new("upload-files")
}

pub fn files_close() -> Id {
    Id::new("upload-files-close")
}

fn files_scroll() -> Id {
    Id::new("upload-files-scroll")
}

pub fn file_tile(i: usize) -> Id {
    Id::new("upload-files-tile").index(i as u32)
}

pub fn files_select() -> Id {
    Id::new("upload-files-select")
}

pub fn next_upload_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

pub fn short_name(url: &str) -> String {
    let last = url.trim_end_matches('/').rsplit('/').next().unwrap_or(url);
    last.chars().take(24).collect()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UploadState {
    pub servers: bool,
    pub files: bool,
    draft: u32,
    added: u32,
    pub owner: Option<String>,
    list: Vec<String>,
    pub items: Vec<(u64, Upload)>,
    pub remote: Vec<Blob>,
    picked: Vec<usize>,
    publishing: bool,
    pub error: String,
    pub published: Option<String>,
    pub intents: Vec<UploadIntent>,
}

impl UploadState {
    pub fn title_field(&self) -> Id {
        Id::new("upload-title").index(self.draft)
    }

    pub fn about_field(&self) -> Id {
        Id::new("upload-about").index(self.draft)
    }

    pub fn server_field(&self) -> Id {
        Id::new("upload-server-field").index(self.added)
    }

    pub fn draft(&self) -> u32 {
        self.draft
    }

    pub fn server_urls(&self) -> Vec<String> {
        self.list.clone()
    }

    fn shown_servers(&self) -> Vec<&str> {
        if self.list.is_empty() {
            vec![DEFAULT_SERVER]
        } else {
            self.list.iter().map(String::as_str).collect()
        }
    }

    pub fn uploads(&self) -> Vec<Upload> {
        self.items.iter().map(|(_, u)| u.clone()).collect()
    }

    pub fn video_url(&self) -> Option<&str> {
        self.first_url(Role::Video)
    }

    fn first_url(&self, role: Role) -> Option<&str> {
        self.items
            .iter()
            .filter(|(_, u)| u.role == role)
            .find_map(|(_, u)| u.blob().map(|b| b.url.as_str()))
    }

    fn has_videos(&self) -> bool {
        self.items.iter().any(|(_, u)| u.role == Role::Video)
    }

    fn clear_draft(&mut self) {
        self.draft += 1;
        self.items.clear();
        self.publishing = false;
        self.error.clear();
    }

    pub fn reset_owner(&mut self, owner: Option<String>) {
        if self.owner.is_some() {
            self.clear_draft();
        }
        self.owner = owner;
        self.list.clear();
        self.remote.clear();
        self.picked.clear();
    }

    pub fn close(&mut self) {
        self.servers = false;
        self.files = false;
    }

    pub fn refuse_signed_out(&mut self) {
        tracing::info!(intents = self.intents.len(), "sign in to upload");
        self.intents.clear();
        self.files = false;
        self.publishing = false;
    }

    pub fn receive(&mut self, draft: u32, news: UploadNews) {
        match news {
            UploadNews::Servers(list) => {
                self.list = list;
                return;
            }
            UploadNews::Files(files) => {
                self.remote = files;
                self.picked.clear();
                return;
            }
            _ => {}
        }
        if draft != self.draft {
            return;
        }
        match news {
            UploadNews::Started(id, upload) => {
                self.error.clear();
                self.items.push((id, upload));
            }
            UploadNews::Finished(id, sent) => {
                if let Some((_, u)) = self.items.iter_mut().find(|(i, _)| *i == id) {
                    u.sent = sent;
                }
            }
            UploadNews::Published(key) => {
                self.clear_draft();
                self.published = Some(key);
            }
            UploadNews::Failed(why) => {
                self.publishing = false;
                self.error = why;
            }
            UploadNews::Servers(_) | UploadNews::Files(_) => {}
        }
    }

    pub fn apply(&mut self, r: &Responses, q: &Query) {
        if r.clicked(manage()) {
            self.servers = true;
        }
        if r.clicked(servers_close()) || r.cancelled(servers_dialog()) {
            self.servers = false;
        }
        if r.clicked(files_close()) || r.cancelled(files_dialog()) {
            self.files = false;
        }
        if r.clicked(clear()) {
            self.clear_draft();
        }
        if r.clicked(video()) {
            self.intents.push(UploadIntent::Video);
        }
        if r.clicked(choose_file()) {
            self.files = true;
            self.intents.push(UploadIntent::Files);
        }
        if r.clicked(thumbnail()) {
            self.intents.push(UploadIntent::Thumb);
        }
        if r.clicked(generate()) {
            match self.video_url().map(str::to_string) {
                Some(source) => {
                    self.error.clear();
                    self.intents.push(UploadIntent::Generate { source });
                }
                None => {
                    tracing::warn!("no video to make a thumbnail from");
                    self.error = "Please upload at least 1 video".to_string();
                }
            }
        }
        if r.clicked(publish_button()) && !self.publishing {
            self.publishing = true;
            self.error.clear();
            self.intents.push(UploadIntent::Publish {
                title: q.field_text(self.title_field()).to_string(),
                summary: q.field_text(self.about_field()).to_string(),
            });
        }
        self.items.retain(|(id, _)| !r.clicked(delete(*id)));
        self.apply_servers(r, q);
        self.apply_files(r);
    }

    fn apply_servers(&mut self, r: &Responses, q: &Query) {
        let mut changes = Vec::new();
        for (i, server) in self.shown_servers().iter().enumerate() {
            if r.clicked(server_remove(i)) {
                changes.push((server.to_string(), false));
            }
        }
        for (i, server) in SUGGESTED.iter().enumerate() {
            if r.clicked(suggested_add(i)) {
                changes.push((server.to_string(), true));
            }
        }
        if r.clicked(server_add()) {
            let typed = q.field_text(self.server_field()).trim();
            if media::server_url(typed).is_ok() {
                changes.push((typed.to_string(), true));
                self.added += 1;
            }
        }
        for (server, present) in changes {
            self.error.clear();
            self.intents.push(UploadIntent::Change { server, present });
        }
    }

    fn apply_files(&mut self, r: &Responses) {
        for i in 0..self.remote.len() {
            if r.clicked(file_tile(i)) {
                match self.picked.iter().position(|p| *p == i) {
                    Some(at) => {
                        self.picked.remove(at);
                    }
                    None => self.picked.push(i),
                }
            }
        }
        if r.clicked(files_select()) {
            let files = self
                .picked
                .iter()
                .filter_map(|i| self.remote.get(*i).cloned())
                .collect();
            self.intents.push(UploadIntent::Add(files));
            self.picked.clear();
            self.files = false;
        }
    }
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
        t.row()
            .part("upload_bar")
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .named("servers");
        let count = format!("Uploading to {} servers", self.state.shown_servers().len());
        t.text("upload_text", &count).shrinks();
        self.pill(
            t,
            "upload_manage",
            manage(),
            "Manage Servers",
            "servers.button",
        );
        t.end();

        let part = if self.view.previewing && self.state.video_url().is_some() {
            "upload_drop_video"
        } else {
            "upload_drop"
        };
        t.row()
            .part(part)
            .id(drop_box())
            .h(width / VIDEO_RATIO)
            .align(Align::Center)
            .justify(Justify::Center)
            .named("drop");
        if !self.state.has_videos() {
            self.choices(t, true);
        }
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
        let mut problems = publish::problems(self.title, &self.state.uploads());
        if !self.state.error.is_empty() {
            problems.push(self.state.error.clone());
        }
        for (i, problem) in problems.iter().enumerate() {
            t.text("upload_problem", &format!("#{}: {problem}", i + 1))
                .named(&format!("problem.{i}"));
        }
        t.end();
        self.uploads(t);
    }

    fn choices(&self, t: &mut Tree, named: bool) {
        let name = |i| named.then_some(i);
        self.choice(t, video(), Some("upload"), "Upload Video", name(0));
        t.text("upload_text", "or");
        self.choice(t, choose_file(), None, "Choose file.", name(1));
    }

    fn uploads(&self, t: &mut Tree) {
        if self.state.has_videos() {
            t.col().part("upload_more").align(Align::Start);
            t.text("upload_card_title", "Add more content");
            t.row().part("upload_more_row").align(Align::Center);
            self.choices(t, false);
            t.end();
            t.end();
        }
        if self.state.items.is_empty() {
            return;
        }
        t.col().part("upload_list").align(Align::Stretch);
        for (id, upload) in &self.state.items {
            t.col().part("upload_item").align(Align::Stretch);
            t.row().align(Align::Center).justify(Justify::SpaceBetween);
            t.text("upload_text", &format!("Upload \"{}\"", upload.name))
                .shrinks();
            t.row().part("upload_item_end").align(Align::Center);
            t.text("upload_item_muted", &upload.server).shrinks();
            t.row().part("upload_remove").id(delete(*id)).focusable();
            t.svg("upload_remove_icon", "x");
            t.end();
            t.end();
            t.end();
            match &upload.sent {
                Sent::Sending => {
                    t.text("upload_text", "Uploading..");
                }
                Sent::Done(blob) => {
                    let size = upload
                        .video
                        .map(|v| format!("{}x{} ", v.width, v.height))
                        .unwrap_or_default();
                    let text = format!("OK  {size}{}", blob.mime);
                    t.text("upload_item_muted", &text);
                }
                Sent::Failed(why) => {
                    t.text("upload_problem", why);
                }
            }
            t.end();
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
        t.col()
            .part("upload_card")
            .align(Align::Stretch)
            .named("side");
        t.text("upload_card_title", "Thumbnail").named("side.title");
        t.stack()
            .part("upload_thumb")
            .h((width - CARD_PAD_DP * 2.0) / VIDEO_RATIO)
            .named("side.drop");
        if let Some(url) = self.state.first_url(Role::Thumb) {
            t.picture("upload_thumb_picture", Some(url)).inset(FILL);
        }
        t.end();
        t.row().part("upload_actions").align(Align::Center);
        for (i, (id, icon, label)) in [
            (thumbnail(), "upload", "Upload"),
            (generate(), "repost", "Generate"),
        ]
        .into_iter()
        .enumerate()
        {
            let part = self.sized("upload_neutral", "upload_neutral_small");
            t.row()
                .part(part)
                .id(id)
                .focusable()
                .align(Align::Center)
                .named(&format!("button.{i}"));
            t.svg("upload_icon", icon);
            t.text(&format!("{part}_text"), label)
                .named(&format!("button.{i}.text"));
            t.end();
        }
        t.end();
        t.end();

        let ready = self.viewer.is_some()
            && !self.state.publishing
            && publish::can_publish(self.title, &self.state.uploads());
        t.col().part("upload_submit").align(Align::Stretch);
        let part = if ready {
            "upload_publish_ready"
        } else {
            "upload_publish"
        };
        self.wide(t, part, publish_button(), "Publish", Some(ready));
        self.wide(t, "upload_clear", clear(), "Clear Draft", None);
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

    fn choice(&self, t: &mut Tree, id: Id, icon: Option<&str>, label: &str, i: Option<usize>) {
        let row = t
            .row()
            .part("upload_choice")
            .id(id)
            .focusable()
            .align(Align::Center);
        if let Some(i) = i {
            row.named(&format!("drop.button.{i}"));
        }
        if let Some(icon) = icon {
            t.svg("upload_icon", icon);
        }
        let text = t.text("upload_text", label);
        if let Some(i) = i {
            text.named(&format!("drop.button.{i}.text"));
        }
        t.end();
    }

    fn wide(&self, t: &mut Tree, part: &str, id: Id, label: &str, ready: Option<bool>) {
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
        match ready {
            Some(ready) => {
                if ready {
                    row.focusable().named("submit");
                } else {
                    row.disabled(true).named("submit");
                }
                t.text(&format!("{part}_text"), label).named("submit.text");
            }
            None => {
                row.focusable();
                t.text(&format!("{part}_text"), label);
            }
        }
        t.end();
    }
}

pub fn dialog(t: &mut Tree, q: &Query, state: &UploadState) {
    if state.servers {
        servers_modal(t, q, state);
    }
    if state.files {
        files_modal(t, state);
    }
}

fn add_button(t: &mut Tree, part: &str, id: Id, on: bool, name: Option<&str>) {
    let row = t.row().part(part).id(id).align(Align::Center);
    let row = if on {
        row.focusable()
    } else {
        row.disabled(true)
    };
    if let Some(name) = name {
        row.named(name);
    }
    let text = t.text(&format!("{part}_text"), "Add");
    if let Some(name) = name {
        text.named(&format!("{name}.text"));
    }
    t.end();
}

fn servers_modal(t: &mut Tree, q: &Query, state: &UploadState) {
    let desk = has_side(t.width);
    let part = if desk {
        "upload_add"
    } else {
        "upload_add_small"
    };
    let typed = q.field_text(state.server_field()).trim();
    let valid = media::server_url(typed).is_ok();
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
        let shown = state.shown_servers();
        for (i, server) in shown.iter().enumerate() {
            t.row()
                .part("upload_server")
                .align(Align::Center)
                .justify(Justify::SpaceBetween)
                .named(&indexed("dialog.row", i));
            t.text("upload_text", server).shrinks();
            let row = t
                .row()
                .part("upload_remove")
                .id(server_remove(i))
                .focusable();
            if i == 0 {
                row.named("dialog.action.1");
            }
            t.svg("upload_remove_icon", "x");
            t.end();
            t.end();
        }
        t.text("upload_heading", "Add server");
        t.row().part("upload_add_row").align(Align::Stretch);
        t.col()
            .part("upload_server_box")
            .align(Align::Stretch)
            .expand()
            .named("dialog.input");
        t.field(state.server_field(), "https://my-media-server.com")
            .part("upload_about_field")
            .surface_none()
            .h(24.0);
        t.end();
        add_button(t, part, server_add(), valid, Some("dialog.action.2"));
        t.end();
        t.text("upload_heading", "Suggested Servers");
        for (i, server) in SUGGESTED.iter().enumerate() {
            if shown.contains(server) {
                continue;
            }
            t.row()
                .part("upload_server")
                .align(Align::Center)
                .justify(Justify::SpaceBetween);
            t.text("upload_text", server).shrinks();
            add_button(t, part, suggested_add(i), true, None);
            t.end();
        }
        if !state.error.is_empty() {
            t.text("upload_problem", &state.error);
        }
    });
}

fn indexed(name: &str, i: usize) -> String {
    if i == 0 {
        name.to_string()
    } else {
        format!("{name}.{i}")
    }
}

fn size_text(bytes: u64) -> String {
    const MIB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= MIB {
        format!("{:.0}MiB", bytes as f64 / MIB)
    } else {
        format!("{:.0}KiB", bytes as f64 / 1024.0)
    }
}

fn files_modal(t: &mut Tree, state: &UploadState) {
    let frame = dialog::Modal {
        id: files_dialog(),
        kind: dialog::Kind::Closable(files_close()),
        scroll: files_scroll(),
        panel: "dialog_panel_tight",
        sheet: "dialog_sheet_tight",
        width_dp: dialog::WIDTH_DP,
        tallest_dp: FILES_TALLEST_DP,
    };
    dialog::modal(t, frame, |t| {
        dialog::title(t, "dialog_title_text", "File List", None);
        for (row, files) in state.remote.chunks(FILES_ACROSS).enumerate() {
            t.row().part("upload_files_row").align(Align::Start);
            for column in 0..FILES_ACROSS {
                let i = row * FILES_ACROSS + column;
                let Some(file) = files.get(column) else {
                    t.col().part("upload_tile_gap").expand();
                    t.end();
                    continue;
                };
                let part = if state.picked.contains(&i) {
                    "upload_tile_on"
                } else {
                    "upload_tile"
                };
                let row = if file.mime.starts_with("image/") {
                    t.stack()
                } else {
                    t.col()
                };
                row.part(part)
                    .id(file_tile(i))
                    .focusable()
                    .expand()
                    .align(Align::Center)
                    .justify(Justify::Center);
                if file.mime.starts_with("image/") {
                    t.picture("upload_thumb_picture", Some(&file.url))
                        .inset(FILL);
                } else {
                    t.text("upload_tile_text", &size_text(file.size));
                    t.text("upload_tile_text", &file.mime).shrinks();
                }
                t.end();
            }
            t.end();
        }
        let on = !state.picked.is_empty();
        let part = if on {
            "upload_publish_ready"
        } else {
            "upload_publish"
        };
        let button = t
            .row()
            .part(part)
            .id(files_select())
            .align(Align::Center)
            .justify(Justify::Center);
        if on {
            button.focusable();
        } else {
            button.disabled(true);
        }
        t.text(&format!("{part}_text"), "Select");
        t.end();
    });
}
