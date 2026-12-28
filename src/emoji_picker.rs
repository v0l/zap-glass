use glass_bench::core::flow::Justify;
use glass_bench::widgets::{Align, Id, Query, Responses, Tree};

pub const WIDTH_DP: f32 = 280.0;
pub const HEIGHT_DP: f32 = 300.0;
const ANCHOR_GAP_DP: f32 = 5.0;
const ROW_DP: f32 = 36.0;
const COLUMNS: u32 = 7;
const CUSTOM_DP: f32 = 24.0;
const CUSTOM_TAB: usize = TABS.len();
const TONES: [SkinTone; 6] = [
    SkinTone::Default,
    SkinTone::Light,
    SkinTone::MediumLight,
    SkinTone::Medium,
    SkinTone::MediumDark,
    SkinTone::Dark,
];

use emojis::{Group, SkinTone};

const TABS: [(&str, &str, &[Group]); 8] = [
    (
        "emoji-people",
        "Smileys & People",
        &[Group::SmileysAndEmotion, Group::PeopleAndBody],
    ),
    (
        "emoji-nature",
        "Animals & Nature",
        &[Group::AnimalsAndNature],
    ),
    ("emoji-foods", "Food & Drink", &[Group::FoodAndDrink]),
    ("emoji-activity", "Activity", &[Group::Activities]),
    ("emoji-places", "Travel & Places", &[Group::TravelAndPlaces]),
    ("emoji-objects", "Objects", &[Group::Objects]),
    ("emoji-symbols", "Symbols", &[Group::Symbols]),
    ("emoji-flags", "Flags", &[Group::Flags]),
];

pub fn menu() -> Id {
    Id::new("emoji-picker")
}

pub fn anchor() -> Id {
    Id::new("emoji-picker-anchor")
}

pub fn search() -> Id {
    Id::new("emoji-picker-search")
}

pub fn tab(i: usize) -> Id {
    Id::new("emoji-picker-tab").index(i as u32)
}

pub fn cell(i: usize) -> Id {
    Id::new("emoji-picker-cell").index(i as u32)
}

pub fn tone(i: usize) -> Id {
    Id::new("emoji-picker-tone").index(i as u32)
}

pub fn tones() -> Id {
    Id::new("emoji-picker-tones")
}

fn list(tab: usize) -> Id {
    Id::new("emoji-picker-list").index(tab as u32)
}

#[derive(Default)]
pub struct EmojiPicker {
    pub open: bool,
    pub tab: usize,
    pub query: String,
    pub tone: usize,
    pub picking_tone: bool,
}

fn tone_dot(t: &mut Tree, id: Id, i: usize) {
    t.row()
        .part("emoji_tone")
        .id(id)
        .focusable()
        .align(Align::Center)
        .justify(Justify::Center);
    t.stack().part(&format!("emoji_tone_{i}"));
    t.end();
    t.end();
}

pub struct Choice<'a> {
    pub insert: String,
    pub native: Option<&'a str>,
    pub image: Option<&'a str>,
}

impl EmojiPicker {
    pub fn choices<'a>(&self, custom: &'a [(String, String)]) -> Vec<Choice<'a>> {
        let query = self.query.trim().to_lowercase();
        let own = |(name, url): &'a (String, String)| Choice {
            insert: format!(":{name}:"),
            native: None,
            image: Some(url.as_str()),
        };
        let tone = TONES[self.tone];
        let native = move |e: &'static emojis::Emoji| {
            let e = e.with_skin_tone(tone).unwrap_or(e);
            Choice {
                insert: e.as_str().to_string(),
                native: Some(e.as_str()),
                image: None,
            }
        };
        if !query.is_empty() {
            let matched = custom
                .iter()
                .filter(|c| c.0.to_lowercase().contains(&query))
                .map(own);
            let known = emojis::iter()
                .filter(|e| e.name().contains(&query) || e.shortcodes().any(|s| s.contains(&query)))
                .map(native);
            return matched.chain(known).collect();
        }
        match TABS.get(self.tab) {
            Some((_, _, groups)) => groups.iter().flat_map(|g| g.emojis()).map(native).collect(),
            None => custom.iter().map(own).collect(),
        }
    }

    pub fn handle(
        &mut self,
        r: &Responses,
        query: &str,
        custom: &[(String, String)],
    ) -> Option<String> {
        if !self.open {
            return None;
        }
        self.query = query.to_string();
        if r.cancelled(menu()) {
            self.open = false;
            return None;
        }
        for i in 0..=CUSTOM_TAB {
            if r.clicked(tab(i)) {
                self.tab = i;
            }
        }
        if r.clicked(tones()) {
            self.picking_tone = true;
        }
        for i in 0..TONES.len() {
            if self.picking_tone && r.clicked(tone(i)) {
                self.tone = i;
                self.picking_tone = false;
            }
        }
        let picked = self
            .choices(custom)
            .into_iter()
            .enumerate()
            .find(|(i, _)| r.clicked(cell(*i)))
            .map(|(_, c)| c.insert);
        if picked.is_some() {
            self.open = false;
        }
        picked
    }

    pub fn build_anchor(&self, t: &mut Tree) {
        t.stack().id(anchor()).w(WIDTH_DP).h(0.0);
        t.end();
    }

    pub fn build(&self, t: &mut Tree, q: &Query, custom: &[(String, String)]) {
        if !self.open {
            return;
        }
        t.menu(menu(), anchor());
        t.col()
            .w(WIDTH_DP)
            .h(HEIGHT_DP + ANCHOR_GAP_DP)
            .align(Align::Stretch);
        t.stack()
            .h(HEIGHT_DP)
            .align(Align::Stretch)
            .named("picker.box");
        t.col()
            .part("emoji_picker")
            .align(Align::Stretch)
            .named("picker");
        t.row().part("emoji_tabs").align(Align::Center);
        let tabs = TABS.iter().map(|t| t.0);
        let own = (!custom.is_empty()).then_some("face");
        for (i, icon) in tabs.chain(own).enumerate() {
            t.row()
                .part("emoji_tab")
                .id(tab(i))
                .focusable()
                .flex(1.0)
                .align(Align::Center)
                .justify(Justify::Center)
                .selected(i == self.tab);
            let part = if i == self.tab {
                "emoji_tab_icon_on"
            } else {
                "emoji_tab_icon"
            };
            t.svg(part, icon);
            t.end();
        }
        t.end();
        t.col().part("emoji_search").align(Align::Stretch);
        t.row().align(Align::Center);
        if self.picking_tone {
            t.row().flex(1.0).justify(Justify::SpaceBetween);
            for i in 0..TONES.len() {
                tone_dot(t, tone(i), i);
            }
            t.end();
        } else {
            t.row()
                .part("emoji_search_box")
                .flex(1.0)
                .align(Align::Center);
            t.svg("emoji_search_icon", "search");
            t.field(search(), "Search")
                .part("emoji_search_field")
                .surface_none()
                .flex(1.0);
            t.end();
            tone_dot(t, tones(), self.tone);
        }
        t.end();
        t.end();
        let heading = match TABS.get(self.tab) {
            _ if !self.query.trim().is_empty() => "Search Results",
            Some(tab) => tab.1,
            None => "Custom",
        };
        t.row().part("emoji_title").align(Align::Center);
        t.text("emoji_heading", heading);
        t.end();
        let choices = self.choices(custom);
        let columns = COLUMNS as usize;
        let rows = choices.len().div_ceil(columns);
        let (first, last) = q.window(list(self.tab), rows, ROW_DP);
        t.scroll(list(self.tab)).flex(1.0);
        t.col().align(Align::Stretch);
        t.stack().h(first as f32 * ROW_DP);
        t.end();
        t.grid(COLUMNS).part("emoji_grid").align(Align::Stretch);
        let shown = choices.iter().enumerate().take(last * columns);
        for (i, c) in shown.skip(first * columns) {
            t.row()
                .part("emoji_cell")
                .id(cell(i))
                .focusable()
                .align(Align::Center)
                .justify(Justify::Center);
            match (c.native, c.image) {
                (Some(native), _) => {
                    t.text("emoji_native", native);
                }
                (None, image) => {
                    t.picture("emoji_custom", image).size(CUSTOM_DP, CUSTOM_DP);
                }
            }
            t.end();
        }
        t.end();
        t.stack().h(rows.saturating_sub(last) as f32 * ROW_DP);
        t.end();
        t.end();
        t.end();
        t.end();
        t.end();
        t.end();
        t.end();
    }
}
