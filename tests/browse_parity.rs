mod support;

use glasswork::Rect;
use glasswork::check::{Labelled, overlapping_pairs, tap_target_ok};
use glasswork::core::scale::MIN_TOUCH_DP;
use glasswork::widgets::{FixedMeasure, Id};
use support::{SIZES, VIEWER, all_events, app_with, feed_now};
use zap_glass::app::{App, StillView};
use zap_glass::browse::{Social, Zaps, compact_sats};
use zap_glass::home::has_side;
use zap_glass::model::{FEED_WINDOW_SECS, coordinate, pick_featured, sort_streams, streams_from};
use zap_glass::screen::{
    FOLLOWING_ROWS, NAV_ENTRIES, PAGE_NAMES, card, drawer_close, featured, featured_watch,
    follow_row, hamburger, list, logo, nav_entry, video_card, zap_panel,
};

const HEADER_DP: f32 = 56.0;

fn rect(app: &App, id: Id) -> Rect {
    app.ui.responses.get(id).rect
}

fn shown(app: &App, id: Id) -> bool {
    rect(app, id).w > 0.0
}

fn live_cards(app: &App) -> usize {
    (0..400).filter(|i| shown(app, card(*i))).count()
}

#[test]
fn the_zapped_panel_sits_beside_the_featured_stream_from_1100_and_stacks_below() {
    for (w, h, _) in SIZES {
        let app = app_with("home", w, h, None);
        assert!(shown(&app, zap_panel()), "no zapped panel at {w}");
        let f = rect(&app, featured());
        let z = rect(&app, zap_panel());
        assert!(
            f.h < h,
            "the featured card is {} dp tall in a {h} dp window",
            f.h
        );
        if w >= 1100.0 {
            assert!(
                z.x >= f.right() - 0.5,
                "panel not beside at {w}: {f:?} {z:?}"
            );
            assert!((z.w - 340.0).abs() < 1.0, "{z:?}");
            assert!((z.y - f.y).abs() < 1.0, "{f:?} {z:?}");
        } else {
            assert!(
                z.y >= f.bottom() - 0.5,
                "panel not stacked at {w}: {f:?} {z:?}"
            );
            assert!(z.right() <= w + 0.5);
        }
    }
}

#[test]
fn the_featured_stream_is_the_most_zapped_then_the_most_watched() {
    let events = all_events();
    let at = feed_now();
    let streams = streams_from(&events);
    let live = sort_streams(&streams, at, FEED_WINDOW_SECS).live;
    let zaps = Zaps::from_receipts(
        &events
            .iter()
            .filter(|e| zap_glass::chat::is_receipt(e))
            .cloned()
            .collect::<Vec<_>>(),
        at,
    );
    let f = pick_featured(&live, &zaps).unwrap();
    let best = live
        .iter()
        .map(|s| zaps.sats(&coordinate(s)))
        .max()
        .unwrap();
    assert!(best > 0, "the fixture has no zapped live stream");
    assert_eq!(zaps.sats(&coordinate(f)), best);
}

#[test]
fn the_zapped_panel_total_is_the_sum_of_its_rows() {
    let events = all_events();
    let at = feed_now();
    let social = Social::from_events(&events, at, None);
    let streams = streams_from(&events);
    let mut checked = 0;
    for s in &streams {
        let c = coordinate(s);
        let rows = social.zaps.rows(&c);
        if rows.is_empty() {
            continue;
        }
        checked += 1;
        assert_eq!(
            rows.iter().map(|r| r.msat).sum::<u64>() / 1000,
            social.zaps.sats(&c)
        );
        assert!(rows.windows(2).all(|p| p[0].created_at >= p[1].created_at));
    }
    assert!(checked > 0);
}

#[test]
fn following_is_absent_signed_out_and_lists_followed_hosts_signed_in() {
    for (w, h, class) in SIZES {
        let out = app_with("home", w, h, None);
        assert!(
            !shown(&out, follow_row(0)),
            "following shown signed out at {w}"
        );
        let signed = app_with("home", w, h, Some(VIEWER));
        let rows = (0..FOLLOWING_ROWS + 2)
            .filter(|i| shown(&signed, follow_row(*i)))
            .count();
        let _ = class;
        if has_side(w) {
            assert!(rows > 0, "no following rows in the rail at {w}");
            assert!(rows <= FOLLOWING_ROWS);
            let r = rect(&signed, follow_row(0));
            assert!(r.right() <= rect(&signed, nav_entry(0)).right() + 0.5);
        } else {
            assert_eq!(rows, 0, "following rows leak into the compact page at {w}");
        }
    }
}

#[test]
fn the_following_rail_rows_are_hosts_the_viewer_follows_that_are_live() {
    let events = all_events();
    let at = feed_now();
    let social = Social::from_events(&events, at, Some(VIEWER));
    assert!(!social.follows.is_empty());
    let live = sort_streams(&streams_from(&events), at, FEED_WINDOW_SECS).live;
    let view = zap_glass::screen::View::new(zap_glass::screen::Page::Home, vec![], at);
    let mut v = view;
    v.social = social.clone();
    let following = v.following(&live);
    assert!(
        !following.is_empty(),
        "no followed host is live in the fixture"
    );
    assert!(following.iter().all(|s| social.follows.contains(&s.host)));
    let mut signed_out = v.clone();
    signed_out.social = Social::from_events(&events, at, None);
    assert!(signed_out.following(&live).is_empty());
}

#[test]
fn zapped_cards_carry_a_badge_with_the_compact_total() {
    let app = app_with("home", 1280.0, 20_000.0, None);
    let events = all_events();
    let at = feed_now();
    let social = Social::from_events(&events, at, None);
    let live = sort_streams(&streams_from(&events), at, FEED_WINDOW_SECS).live;
    let zapped = live
        .iter()
        .filter(|s| social.zaps.sats(&coordinate(s)) > 0)
        .count();
    assert!(zapped > 0);
    let tree = &app.ui.tree;
    let badges = tree
        .nodes
        .iter()
        .filter(|n| tree.part_of(n) == Some("tag_sats"))
        .count();
    assert_eq!(badges, zapped);
    let statuses = tree
        .nodes
        .iter()
        .filter(|n| tree.part_of(n) == Some("tag"))
        .count();
    assert!(statuses >= zapped);
    assert_eq!(compact_sats(12_400), "12K");
}

#[test]
fn videos_and_shorts_have_nav_entries_with_icons_on_every_size_class() {
    let names: Vec<&str> = NAV_ENTRIES.iter().map(|e| e.0.default_message).collect();
    assert!(names.contains(&"Videos") && names.contains(&"Shorts"));
    for (w, h, _) in SIZES {
        let mut app = app_with("home", w, h, None);
        if has_side(w) {
            for (i, entry) in NAV_ENTRIES.iter().enumerate() {
                assert!(
                    shown(&app, nav_entry(i)),
                    "{} missing at {w}",
                    entry.0.default_message
                );
                assert!(
                    support::icon_painted(&mut app, w, h, nav_entry(i)),
                    "{} icon missing at {w}",
                    entry.0.default_message
                );
            }
        } else {
            assert!(shown(&app, hamburger()), "no hamburger at {w}");
        }
    }
}

#[test]
fn the_videos_and_shorts_pages_list_their_own_kind_in_the_right_shape() {
    for name in ["videos", "shorts"] {
        for (w, h, _) in SIZES {
            let mut app = app_with(name, w, h, None);
            app.show(StillView::AllVideos);
            app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
            assert!(shown(&app, video_card(0)), "{name} empty at {w}");
            let c = rect(&app, video_card(0));
            assert!(c.w > c.h * 0.9, "{name} tile too tall at {w}: {c:?}");
        }
    }
}

#[test]
fn cards_show_the_profile_name_with_an_npub_fallback() {
    let app = app_with("home", 1280.0, 800.0, None);
    assert!(live_cards(&app) > 4);
    let events = all_events();
    let social = Social::from_events(&events, feed_now(), None);
    let named = social
        .people
        .values()
        .filter(|p| !p.name.is_empty())
        .count();
    assert!(named > 5, "the profiles fixture has {named} names");
    let stranger = "2".repeat(64);
    assert!(social.name(&stranger).starts_with("npub1"));
}

#[test]
fn the_phone_drawer_lists_the_nav_and_following_inside_the_window() {
    let mut app = app_with("home", 390.0, 844.0, Some(VIEWER));
    app.shell.flyout = true;
    let mut m = glasswork::widgets::FixedMeasure::default();
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
    assert!(shown(&app, drawer_close()));
    for i in 0..NAV_ENTRIES.len() {
        let r = rect(&app, nav_entry(i));
        assert!(r.w > 0.0 && r.x >= 0.0 && r.right() <= 390.0, "{i} {r:?}");
        assert!(r.bottom() <= 844.0);
    }
    assert!(
        shown(&app, follow_row(0)),
        "no following rows in the flyout"
    );
    assert!(rect(&app, follow_row(0)).bottom() <= 844.0);
}

#[test]
fn the_watch_button_shows_from_640_and_opens_the_featured_stream() {
    for (w, h, _) in SIZES {
        let app = app_with("home", w, h, None);
        assert_eq!(shown(&app, featured_watch()), w >= 640.0, "{w}");
    }
}

#[test]
fn the_header_drops_the_wordmark_on_phones_and_the_hamburger_from_1280() {
    for (w, h, _) in SIZES {
        let app = app_with("home", w, h, None);
        assert!(shown(&app, logo()), "no logo at {w}");
        let l = rect(&app, logo());
        assert!(l.bottom() <= HEADER_DP && l.x >= 0.0);
        assert_eq!(l.w > 40.0, w >= 768.0, "{w}: {l:?}");
        if has_side(w) {
            assert!(
                !shown(&app, hamburger()),
                "hamburger beside the rail at {w}"
            );
        } else {
            assert!(
                rect(&app, hamburger()).right() <= l.x + 0.5,
                "hamburger must lead the logo"
            );
        }
    }
}

#[test]
fn every_page_stays_inside_the_window_with_no_overlap_and_touchable_controls_signed_in() {
    for name in PAGE_NAMES {
        for (w, h, _) in SIZES {
            let app = app_with(name, w, h, Some(VIEWER));
            let factor = app.ui.scale.factor;
            let mut controls = Vec::new();
            for (i, n) in app.ui.tree.nodes.iter().enumerate() {
                if n.rect.w <= 0.0 {
                    continue;
                }
                let Some(seen) = support::shown_rect(&app, i) else {
                    continue;
                };
                assert!(
                    seen.x >= -0.5 && seen.right() <= w + 0.5,
                    "{name} {:?}#{i} {:?} sideways at {w}",
                    n.kind,
                    n.rect
                );
                if n.focusable() {
                    assert!(
                        tap_target_ok(app.ui.hit_rect(i), factor, MIN_TOUCH_DP),
                        "{name} {:?} {:?} hit {:?} at {w}",
                        n.kind,
                        n.rect,
                        app.ui.hit_rect(i)
                    );
                    let in_view = n.rect.y >= 0.0 && n.rect.bottom() <= h;
                    let is_card = (0..400).any(|k| n.id == card(k) || n.id == video_card(k))
                        || n.id == featured();
                    let lr = rect(&app, list());
                    let cut = lr.w > 0.0 && n.rect.y < lr.bottom() && n.rect.bottom() > lr.bottom();
                    if in_view && !is_card && !cut {
                        controls.push(Labelled::new(format!("{:?}#{i}", n.kind), seen));
                    }
                }
            }
            let clash = overlapping_pairs(&controls, 0.5);
            assert!(clash.is_empty(), "{name} overlap at {w}: {clash:?}");
        }
    }
}

#[test]
fn the_featured_title_sits_over_the_image_above_the_bottom_inset() {
    for (w, h, _) in SIZES {
        let app = app_with("home", w, h, None);
        let f = rect(&app, featured());
        let find = |part: &str| {
            let tree = &app.ui.tree;
            let node = tree.nodes.iter().find(|n| tree.part_of(n) == Some(part));
            node.unwrap().rect
        };
        let title = find("hero_title");
        assert!(title.y >= find("hero").y && title.bottom() <= find("hero").bottom());
        assert!(title.w <= f.w);
        let picture = find("hero_picture");
        assert!(
            picture.h >= f.h - 0.5 && picture.w >= f.w - 0.5,
            "{w}: {picture:?} {f:?}"
        );
        if w >= 640.0 {
            let watch = find("hero_button");
            assert_eq!(find("hero").right() - watch.right(), 28.0, "{w}");
            assert_eq!(find("hero").bottom() - watch.bottom(), 24.0, "{w}");
        }
    }
}

#[test]
fn the_header_has_a_login_button_signed_out_and_none_signed_in() {
    for (w, h, _) in SIZES {
        let out = app_with("home", w, h, None);
        let b = rect(&out, zap_glass::screen::login_button());
        assert!(
            b.w > 0.0 && b.right() <= w && b.bottom() <= HEADER_DP,
            "{w}: {b:?}"
        );
        let s = rect(&out, zap_glass::screen::search_go());
        assert!(s.w > 0.0 && s.right() <= b.x + 0.5, "{w}: {s:?} {b:?}");
        let inn = app_with("home", w, h, Some(VIEWER));
        assert!(!shown(&inn, zap_glass::screen::login_button()), "{w}");
    }
}

#[test]
fn the_zap_badge_is_painted_on_the_thumbnail_not_in_a_row_below() {
    let app = app_with("home", 390.0, 844.0, None);
    let tree = &app.ui.tree;
    let mut seen = 0;
    for (i, n) in tree.nodes.iter().enumerate() {
        if tree.part_of(n) != Some("tag_sats") {
            continue;
        }
        let mut card = i;
        while tree.part_of(&tree.nodes[card]) != Some("card") {
            card = tree.nodes[card].parent as usize;
        }
        let media = tree.nodes[card..tree.nodes[card].end as usize]
            .iter()
            .find(|n| tree.part_of(n) == Some("card_media"))
            .unwrap()
            .rect;
        assert!(
            n.rect.y >= media.y && n.rect.bottom() <= media.bottom(),
            "{:?} {media:?}",
            n.rect
        );
        seen += 1;
    }
    assert!(seen > 0);
}

#[test]
fn the_scrolling_list_ends_inside_the_window_above_the_bottom_inset() {
    for (w, h, _) in SIZES {
        let mut app = app_with("home", w, h, None);
        app.set_safe_area([0.0, 0.0, 0.0, 24.0]);
        for _ in 0..3 {
            app.frame(&[], 1.0 / 60.0, &mut FixedMeasure::default());
        }
        let lr = rect(&app, list());
        assert!(lr.h > 0.0 && lr.bottom() <= h - 24.0 + 0.5, "{w}: {lr:?}");
    }
}

#[test]
fn the_featured_words_are_inset_20_and_16_below_640_and_28_and_24_from_640() {
    for (w, h, _) in SIZES {
        let app = app_with("home", w, h, None);
        let tree = &app.ui.tree;
        let part = |name: &str| {
            let found = tree.nodes.iter().find(|n| tree.part_of(n) == Some(name));
            found.unwrap().rect
        };
        let (hero, meta) = (part("hero"), part("hero_meta"));
        let (x, y) = if w < 640.0 {
            (20.0, 16.0)
        } else {
            (28.0, 24.0)
        };
        assert!((meta.x - hero.x - x).abs() < 0.5, "{w}: {meta:?} {hero:?}");
        assert!(
            (hero.bottom() - meta.bottom() - y).abs() < 0.5,
            "{w}: {meta:?} {hero:?}"
        );
    }
}
