use std::path::Path;
use std::sync::Arc;

use anyhow::Result;
use glass_bench::core::SizeClass;
use glass_bench::core::input::Event;
use glass_bench::core::nav::NavStack;
use glass_bench::render::image_out::write_png;
use glass_bench::widgets::{FrameInfo, Id, Look, Measurer, Query, Responses, Tree, Ui};
use glass_bench::{Gpu, Painter, Rect, Renderer, Scale};

use crate::account_screen::{AccountScreen, qr_node};
use crate::screen::{PLACEHOLDER_CARDS, Shell, list, thumb};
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
        _ => Look::cinema(),
    }
}

pub struct App {
    pub ui: Ui,
    pub nav: NavStack<u32>,
    pub shell: Shell,
    pub account: AccountScreen,
    pub controller: Option<Controller>,
}

impl App {
    pub fn new(look: Look, scale: Scale) -> App {
        let account = AccountScreen::default();
        App {
            ui: Ui::new(look, scale),
            nav: NavStack::new(0),
            shell: Shell::default(),
            account,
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

    fn follow_qr(&mut self) {
        let Some(c) = &self.controller else { return };
        let wanted = self.shell.tab == crate::screen::ACCOUNT_TAB && self.account.session.is_none();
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
}

impl App {
    pub fn resize(&mut self, scale: Scale) {
        self.ui.scale = scale;
    }

    pub fn class(&self) -> SizeClass {
        self.ui.scale.size_class()
    }

    pub fn frame(&mut self, events: &[Event], dt: f32, meas: &mut dyn Measurer) -> FrameInfo {
        let class = self.class();
        if let Some(c) = &self.controller {
            c.pump(&mut self.account);
        }
        self.follow_qr();
        let shell = &mut self.shell;
        let account = &mut self.account;
        let mut build =
            |t: &mut Tree, r: &Responses, q: &Query| shell.build(t, r, q, class, account);
        let info = self.ui.frame(&mut self.nav, events, dt, meas, &mut build);
        if let Some(c) = &self.controller {
            c.pump(&mut self.account);
        }
        info
    }

    pub fn paint(&mut self, width_px: f32, height_px: f32) -> Painter {
        let mut p = Painter::new(width_px, height_px);
        p.fill(
            Rect::new(0.0, 0.0, width_px, height_px),
            0.0,
            self.ui.look.theme.ink,
        );
        p.snapshot_backdrop();
        self.ui.paint(&mut p);
        self.paint_thumbs(&mut p);
        self.paint_qr(&mut p);
        p
    }

    fn paint_qr(&self, p: &mut Painter) {
        let Some(qr) = &self.account.qr else { return };
        if self.shell.tab != crate::screen::ACCOUNT_TAB || self.account.session.is_some() {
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

    fn paint_thumbs(&self, p: &mut Painter) {
        let k = self.ui.scale.factor;
        let theme = &self.ui.look.theme;
        let view = self.node_rect(list());
        for i in 0..PLACEHOLDER_CARDS {
            let r = self.node_rect(thumb(i));
            let top = r.y.max(view.y);
            let bottom = r.bottom().min(view.bottom());
            if r.w <= 0.0 || bottom <= top {
                continue;
            }
            let rect = Rect::new(r.x * k, top * k, r.w * k, (bottom - top) * k);
            let from = theme.paper.mix(theme.accent, 0.25);
            let to = theme.paper.mix(theme.ink, 0.5);
            p.gradient(rect, theme.radii.card * k, from, to, 135.0);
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
        self.shell.tab = crate::screen::ACCOUNT_TAB;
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
    width: u32,
    height: u32,
    factor: f32,
    theme: &str,
    view: StillView,
) -> Result<(u32, u32, Vec<u8>)> {
    let scale = scale_for(width as f32, height as f32, factor);
    let mut app = App::new(look_named(theme), scale);
    app.show(view);
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, r);
    }
    let p = app.paint(width as f32, height as f32);
    r.render(&p)?;
    r.read_rgba()
}

pub fn write_still(
    gpu: Arc<Gpu>,
    out: &Path,
    width: u32,
    height: u32,
    factor: f32,
    theme: &str,
    view: StillView,
) -> Result<()> {
    let mut r = Renderer::new(gpu)?;
    let (w, h, rgba) = still(&mut r, width, height, factor, theme, view)?;
    write_png(out, w, h, &rgba)
}
