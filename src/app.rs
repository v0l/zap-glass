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
use crate::lumina::LuminaPlayer;
use crate::player_state::Event as PlayEvent;
use crate::stream_page::{self, Watch};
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
    pub watch: Option<Watch>,
    pub player: Option<LuminaPlayer>,
    pub canned: Option<Canned>,
    canned_tex: Option<(glass_bench::render::TextureId, (u32, u32))>,
}

pub struct Canned {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Canned {
    pub fn gradient(w: u32, h: u32) -> Canned {
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                rgba.extend([
                    (x * 255 / w.max(1)) as u8,
                    (y * 255 / h.max(1)) as u8,
                    160,
                    255,
                ]);
            }
        }
        Canned { w, h, rgba }
    }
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
            watch: None,
            player: None,
            canned: None,
            canned_tex: None,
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
        self.view.size_dp = (self.ui.scale.width_dp, self.ui.scale.height_dp);
        self.follow_stream();
        if let Some(c) = &self.controller {
            c.pump(&mut self.account);
        }
        self.follow_qr();
        let shell = &mut self.shell;
        let view = &self.view;
        let thumbs = &mut self.thumbs;
        let account = &mut self.account;
        let watch = self.watch.as_ref();
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
            let mut pane = Pane {
                thumbs,
                account,
                watch,
            };
            shell.build(t, (r, q), class, view, &mut pane)
        };
        let info = self.ui.frame(&mut self.nav, events, dt, meas, &mut build);
        if let Some(c) = &self.controller {
            c.pump(&mut self.account);
        }
        self.view.page = self.shell.page.clone();
        self.drive_player();
        info
    }

    pub fn ensure_player(&mut self, gpu: &Arc<Gpu>) {
        if self.player.is_none() && matches!(self.shell.page, Page::Stream(_)) {
            match LuminaPlayer::new(gpu.clone()) {
                Ok(p) => self.player = Some(p),
                Err(e) => tracing::error!(reason = %e, "player unavailable"),
            }
        }
    }

    fn follow_stream(&mut self) {
        match &self.shell.page {
            Page::Stream(id) => {
                if self.watch.as_ref().is_none_or(|w| &w.id != id) {
                    self.watch = Some(Watch::new(id));
                }
            }
            _ => {
                if self.watch.take().is_some() {
                    if let Some(p) = self.player.as_mut() {
                        p.close();
                    }
                    tracing::info!("stream page closed");
                }
            }
        }
    }

    pub fn send(&mut self, e: PlayEvent) {
        let Some(w) = self.watch.as_mut() else { return };
        let fx = w.state.apply(e);
        if let Some(p) = self.player.as_mut() {
            p.apply(fx);
        }
    }

    fn drive_player(&mut self) {
        let Some(id) = self.watch.as_ref().map(|w| w.id.clone()) else {
            return;
        };
        let r = &self.ui.responses;
        let mut sends = Vec::new();
        let (playing, muted, volume) = {
            let s = &self.watch.as_ref().unwrap().state;
            (
                matches!(s.phase, crate::player_state::Phase::Playing | crate::player_state::Phase::Buffering { .. } | crate::player_state::Phase::Opening),
                s.muted,
                s.volume,
            )
        };
        if r.clicked(stream_page::play()) {
            sends.push(if playing { PlayEvent::Pause } else { PlayEvent::Play });
        }
        if r.clicked(stream_page::mute()) {
            sends.push(PlayEvent::SetMuted(!muted));
        }
        if r.changed(stream_page::volume()) {
            let v = r.value(stream_page::volume()).round().clamp(0.0, 100.0) as u32;
            if v != volume {
                sends.push(PlayEvent::SetVolume(v));
            }
        }
        if r.changed(stream_page::quality()) {
            let i = r.index(stream_page::quality()) as usize;
            let q = i
                .checked_sub(1)
                .and_then(|p| self.watch.as_ref().unwrap().state.qualities.get(p))
                .map(|q| q.index);
            sends.push(PlayEvent::SelectQuality(q));
        }
        if r.clicked(stream_page::retry()) {
            sends.push(PlayEvent::Retry);
        }
        let theatre = r.clicked(stream_page::theatre());
        let back = r.clicked(stream_page::back());
        for e in sends {
            let pause = matches!(e, PlayEvent::Pause);
            let play = matches!(e, PlayEvent::Play);
            self.send(e);
            if let Some(p) = self.player.as_mut()
                && (pause || play)
            {
                p.set_paused(pause);
            }
        }
        if let Some(w) = self.watch.as_mut() {
            if theatre {
                w.theatre = !w.theatre;
            }
        }
        if back {
            self.shell.page = Page::Streams;
            self.view.page = Page::Streams;
            return;
        }
        let source = self
            .view
            .streams
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| s.source().map(str::to_string));
        let opened = self.watch.as_ref().is_some_and(|w| w.opened);
        if !opened && !self.watch.as_ref().is_some_and(|w| w.canned) {
            if let (Some(p), Some(url)) = (self.player.as_mut(), source) {
                p.open(&url, None);
                self.send(PlayEvent::Open);
                if let Some(w) = self.watch.as_mut() {
                    w.opened = true;
                }
            } else if self.player.is_some() {
                self.send(PlayEvent::Failed("this stream has no playable address".to_string()));
                if let Some(w) = self.watch.as_mut() {
                    w.opened = true;
                }
            }
        }
        let events = self.player.as_mut().map(|p| p.tick()).unwrap_or_default();
        for e in events {
            self.send(e);
        }
    }

    pub fn show_canned(&mut self, c: Canned) {
        if let Some(w) = self.watch.as_mut() {
            w.canned = true;
            w.state.apply(PlayEvent::Open);
            w.state.apply(PlayEvent::Opened {
                video: true,
                qualities: Vec::new(),
            });
            w.state.apply(PlayEvent::Frame);
        }
        self.canned = Some(c);
    }

    fn paint_video(&mut self, p: &mut Painter, r: Option<&mut Renderer>) {
        let Some(w) = &self.watch else { return };
        let area = self.node_rect(stream_page::video_area());
        let k = self.ui.scale.factor;
        if area.w <= 0.0 {
            return;
        }
        let px = Rect::new(area.x * k, area.y * k, area.w * k, area.h * k);
        let radius = self.ui.look.theme.radii.card * k;
        p.fill(px, radius, Color::new(0.0, 0.0, 0.0, 1.0));
        let Some(rend) = r else { return };
        if w.canned
            && let Some(c) = &self.canned
        {
            if self.canned_tex.is_none() {
                let id = rend.create_texture(c.w, c.h, &c.rgba);
                self.canned_tex = Some((id, (c.w, c.h)));
            }
            if let Some((id, size)) = self.canned_tex {
                let aspect = size.0 as f32 / size.1 as f32;
                let fit_w = px.w.min(px.h * aspect);
                let fit_h = fit_w / aspect;
                let at = Rect::new(px.x + (px.w - fit_w) / 2.0, px.y + (px.h - fit_h) / 2.0, fit_w, fit_h);
                p.image_cover(id, size, at, 0.0, (0.5, 0.5), Color::new(1.0, 1.0, 1.0, 1.0));
            }
        }
        if let Some(player) = &self.player {
            player.set_area(px);
            if player.has_picture() {
                rend.set_video(Some(player.layer()));
                rend.set_holes(&[(1, px)]);
            } else {
                rend.set_video(None);
                rend.set_holes(&[]);
            }
        }
    }

    pub fn paint(&mut self, width_px: f32, height_px: f32, mut r: Option<&mut Renderer>) -> Painter {
        let mut p = Painter::new(width_px, height_px);
        p.fill(
            Rect::new(0.0, 0.0, width_px, height_px),
            0.0,
            self.ui.look.theme.ink,
        );
        p.snapshot_backdrop();
        self.ui.paint(&mut p);
        self.paint_thumbs(&mut p, r.as_deref_mut());
        self.paint_video(&mut p, r);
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
    Watch,
}

impl App {
    pub fn show(&mut self, view: StillView) {
        if view == StillView::Home {
            return;
        }
        if view == StillView::Watch {
            if !matches!(self.shell.page, Page::Stream(_)) {
                self.shell.page = Page::Stream(crate::screen::SAMPLE_STREAM_ID.to_string());
                self.view.page = self.shell.page.clone();
            }
            self.follow_stream();
            self.show_canned(Canned::gradient(640, 360));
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
