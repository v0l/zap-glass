use std::path::Path;
use std::sync::Arc;

use anyhow::Result;
use glass_bench::core::SizeClass;
use glass_bench::core::input::Event;
use glass_bench::core::nav::NavStack;
use glass_bench::render::image_out::write_png;
use glass_bench::widgets::{FrameInfo, Id, Look, Measurer, Query, Responses, Tree, Ui};
use glass_bench::{Color, Gpu, Painter, Rect, Renderer, Scale, Theme};

use crate::account_screen::{AccountScreen, qr_node};
use crate::images::ImageStore;
use crate::model::Stream;
use crate::screen::{Page, Pane, Shell, Thumb, ThumbSource, View, list};
use crate::session::Controller;
use glass_bench::ui::qr::{QrModules, paint_qr, qr_size};

pub fn scale_for(width_px: f32, height_px: f32, factor: f32) -> Scale {
    let factor = if factor.is_finite() && factor > 0.0 {
        factor
    } else {
        1.0
    };
    Scale {
        factor,
        width_dp: width_px.max(1.0) / factor,
        height_dp: height_px.max(1.0) / factor,
    }
}

pub fn look_named(theme: &str) -> Look {
    match theme {
        "daylight" => Look::flat(),
        "cinema" => Look::cinema(),
        _ => Look::from_theme(Theme::zap_stream()),
    }
}

pub struct App {
    pub ui: Ui,
    pub nav: NavStack<u32>,
    pub shell: Shell,
    pub view: View,
    pub thumbs: Vec<Thumb>,
    pub images: Option<ImageStore>,
    pub account: AccountScreen,
    pub controller: Option<Controller>,
}

impl App {
    pub fn new(look: Look, scale: Scale) -> App {
        App::with_view(look, scale, Page::Home, Vec::new(), 0)
    }

    pub fn with_view(look: Look, scale: Scale, page: Page, streams: Vec<Stream>, now: u64) -> App {
        App {
            ui: Ui::new(look, scale),
            nav: NavStack::new(0),
            shell: Shell::new(page.clone()),
            view: View::new(page, streams, now),
            thumbs: Vec::new(),
            images: None,
            account: AccountScreen::default(),
            controller: None,
        }
    }

    pub fn attach(&mut self, controller: Controller) {
        self.account.session = controller.session_view();
        self.account.store_name = controller.auth().store_name().to_string();
        self.controller = Some(controller);
    }

    pub fn show_qr(&mut self, text: &str) {
        self.account.qr = QrModules::new(text);
    }

    fn on_account(&self) -> bool {
        self.shell.page == Page::Account
    }

    fn follow_qr(&mut self) {
        let wanted = self.on_account() && self.account.session.is_none();
        let Some(c) = &self.controller else { return };
        if wanted && self.account.qr.is_none() && !self.account.qr_dismissed {
            self.account.qr = c.start_qr().and_then(|t| QrModules::new(&t));
            self.account.qr_dismissed = self.account.qr.is_none();
        } else if !wanted && self.account.qr.is_some() {
            c.cancel_qr();
            self.account.qr = None;
        } else if !wanted {
            self.account.qr_dismissed = false;
        }
    }

    pub fn resize(&mut self, scale: Scale) {
        self.ui.scale = scale;
    }

    pub fn class(&self) -> SizeClass {
        self.ui.scale.size_class()
    }

    pub fn set_streams(&mut self, streams: Vec<Stream>) {
        self.view.streams = streams;
        self.view.loading = false;
    }

    pub fn tile_width_dp(&self) -> f32 {
        let class = self.class();
        let w = self.ui.scale.width_dp;
        let rail = if class.side_nav() {
            crate::screen::RAIL_WIDTH_DP
        } else {
            0.0
        };
        let content = (w - rail).min(crate::screen::CONTENT_MAX_DP);
        let pad = 2.0 * 16.0;
        let gap = 12.0;
        let cols = class.columns() as f32;
        ((content - pad - gap * (cols - 1.0)) / cols).max(60.0)
    }

    pub fn frame(&mut self, events: &[Event], dt: f32, meas: &mut dyn Measurer) -> FrameInfo {
        let class = self.class();
        self.view.tile_w = self.tile_width_dp();
        if let Some(c) = &self.controller {
            c.pump(&mut self.account);
        }
        self.follow_qr();
        let shell = &mut self.shell;
        let view = &self.view;
        let thumbs = &mut self.thumbs;
        let account = &mut self.account;
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
            let mut pane = Pane { thumbs, account };
            shell.build(t, (r, q), class, view, &mut pane)
        };
        let info = self.ui.frame(&mut self.nav, events, dt, meas, &mut build);
        if let Some(c) = &self.controller {
            c.pump(&mut self.account);
        }
        self.view.page = self.shell.page.clone();
        info
    }

    pub fn paint(&mut self, width_px: f32, height_px: f32, r: Option<&mut Renderer>) -> Painter {
        let mut p = Painter::new(width_px, height_px);
        p.fill(
            Rect::new(0.0, 0.0, width_px, height_px),
            0.0,
            self.ui.look.theme.ink,
        );
        p.snapshot_backdrop();
        self.ui.paint(&mut p);
        self.paint_thumbs(&mut p, r);
        self.paint_qr(&mut p);
        p
    }

    fn paint_qr(&self, p: &mut Painter) {
        let Some(qr) = &self.account.qr else { return };
        if !self.on_account() || self.account.session.is_some() {
            return;
        }
        let r = self.node_rect(qr_node());
        if r.w <= 0.0 {
            return;
        }
        let k = self.ui.scale.factor;
        let side = (r.w * k).min(r.h * k);
        let shown = qr_size(qr, side, 1.0);
        let at = (r.x * k + (r.w * k - shown) / 2.0, r.y * k);
        paint_qr(p, qr, at, side, 1.0);
    }

    fn node_rect(&self, id: Id) -> Rect {
        self.ui
            .tree
            .find(id)
            .map(|i| self.ui.tree.nodes[i as usize].rect)
            .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0))
    }

    fn paint_thumbs(&mut self, p: &mut Painter, mut r: Option<&mut Renderer>) {
        let k = self.ui.scale.factor;
        let theme = self.ui.look.theme;
        let view = self.node_rect(list());
        let thumbs = self.thumbs.clone();
        for th in thumbs {
            let rect = self.node_rect(th.id);
            let top = rect.y.max(view.y);
            let bottom = rect.bottom().min(view.bottom());
            if rect.w <= 0.0 || bottom <= top {
                continue;
            }
            let area = Rect::new(rect.x * k, rect.y * k, rect.w * k, rect.h * k);
            let radius = theme.radii.card * k;
            p.push_clip(Rect::new(view.x * k, view.y * k, view.w * k, view.h * k));
            match &th.source {
                ThumbSource::Category(g) => {
                    p.gradient(area, radius, Color::hex(g[0]), Color::hex(g[2]), 135.0);
                }
                ThumbSource::Stream(url) => {
                    let tex = match (url, self.images.as_mut(), r.as_deref_mut()) {
                        (Some(u), Some(store), Some(rend)) => store.texture(rend, u),
                        _ => None,
                    };
                    match tex {
                        Some(t) => p.image_cover(
                            t.id,
                            t.size,
                            area,
                            radius,
                            (0.5, 0.5),
                            Color::new(1.0, 1.0, 1.0, 1.0),
                        ),
                        None => p.fill(area, radius, theme.paper.mix(theme.ink, 0.88)),
                    }
                }
            }
            p.pop_clip();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StillView {
    Home,
    Login,
    Account,
}

impl App {
    pub fn show(&mut self, view: StillView) {
        if view == StillView::Home {
            return;
        }
        self.shell.page = Page::Account;
        self.view.page = Page::Account;
        if view == StillView::Login {
            let sample = vec!["ws://127.0.0.1:7777".to_string()];
            if let Ok((uri, _)) = crate::auth::Auth::client_flow(&sample) {
                self.show_qr(&uri.to_string());
            }
        }
        if view == StillView::Account {
            self.account.session = Some(crate::account_screen::SessionView {
                method: "local".to_string(),
                npub: "npub1demo".to_string(),
            });
        }
        self.account.set_profile(crate::account::Profile::default());
    }
}

pub fn still(
    r: &mut Renderer,
    app: &mut App,
    width: u32,
    height: u32,
) -> Result<(u32, u32, Vec<u8>)> {
    app.resize(scale_for(width as f32, height as f32, app.ui.scale.factor));
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, r);
    }
    let p = app.paint(width as f32, height as f32, Some(r));
    r.render(&p)?;
    r.read_rgba()
}

pub struct StillRequest<'a> {
    pub out: &'a Path,
    pub width: u32,
    pub height: u32,
    pub factor: f32,
    pub theme: &'a str,
    pub page: Page,
    pub streams: Vec<Stream>,
    pub now: u64,
    pub image_dir: Option<&'a Path>,
    pub view: StillView,
}

pub fn write_still(gpu: Arc<Gpu>, req: StillRequest) -> Result<()> {
    let mut r = Renderer::new(gpu)?;
    let scale = scale_for(req.width as f32, req.height as f32, req.factor);
    let mut app = App::with_view(look_named(req.theme), scale, req.page, req.streams, req.now);
    app.show(req.view);
    if let Some(dir) = req.image_dir {
        app.images = Some(ImageStore::new(dir, &r));
    }
    let (w, h, rgba) = still(&mut r, &mut app, req.width, req.height)?;
    write_png(req.out, w, h, &rgba)
}
