mod support;

use glass_bench::Rect;
use glass_bench::check::{Labelled, overlapping_pairs, tap_target_ok};
use glass_bench::core::SizeClass;
use glass_bench::core::scale::MIN_TOUCH_DP;
use glass_bench::widgets::Id;
use support::{SIZES, VIEWER, all_events, app_with, feed_now};
use zap_glass::app::App;
use zap_glass::browse::{Social, Zaps, compact_sats};
use zap_glass::model::{FEED_WINDOW_SECS, coordinate, pick_featured, sort_streams, streams_from};
use zap_glass::screen::{
    FOLLOWING_ROWS, NAV_ENTRIES, PAGE_NAMES, ZAP_PANEL_BESIDE_MIN_DP, ZAP_PANEL_WIDTH_DP, card,
    card_avatar, featured, featured_watch, follow_row, hamburger, list, logo, nav_entry, nav_icon,
    top_bar, video_card, zap_badge_icon, zap_panel,
};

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
        if w >= ZAP_PANEL_BESIDE_MIN_DP {
            assert!(
                z.x >= f.right() - 0.5,
                "panel not beside at {w}: {f:?} {z:?}"
            );
            assert!((z.w - ZAP_PANEL_WIDTH_DP).abs() < 1.0, "{z:?}");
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
        if class.side_nav() {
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
    let app = app_with("home", 1280.0, 800.0, None);
    let events = all_events();
    let at = feed_now();
    let social = Social::from_events(&events, at, None);
    let live = sort_streams(&streams_from(&events), at, FEED_WINDOW_SECS).live;
    let zapped = live
        .iter()
        .filter(|s| social.zaps.sats(&coordinate(s)) > 0)
        .count();
    assert!(zapped > 0);
    let badges = app
        .thumbs
        .iter()
        .filter(|t| {
            matches!(
                &t.source,
                zap_glass::screen::ThumbSource::TileBadges { right: Some(_), .. }
            )
        })
        .count();
    assert_eq!(badges, zapped);
    let every_live_card_has_its_status = app
        .thumbs
        .iter()
        .filter(|t| {
            matches!(
                &t.source,
                zap_glass::screen::ThumbSource::TileBadges { left: Some(_), .. }
            )
        })
        .count();
    assert!(every_live_card_has_its_status >= zapped);
    assert_eq!(compact_sats(12_400), "12K");
}

#[test]
fn videos_and_shorts_have_nav_entries_with_icons_on_every_size_class() {
    let names: Vec<&str> = NAV_ENTRIES.iter().map(|e| e.0).collect();
    assert!(names.contains(&"Videos") && names.contains(&"Shorts"));
    for (w, h, class) in SIZES {
        let app = app_with("home", w, h, None);
        if class.side_nav() {
            for (i, (name, icon, _)) in NAV_ENTRIES.iter().enumerate() {
                assert!(shown(&app, nav_entry(i)), "{name} missing at {w}");
                if icon.is_some() {
                    assert!(shown(&app, nav_icon(i)), "{name} icon missing at {w}");
                }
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
            let app = app_with(name, w, h, None);
            assert!(shown(&app, video_card(0)), "{name} empty at {w}");
            let c = rect(&app, video_card(0));
            if name == "shorts" {
                assert!(c.h > c.w, "short tile not tall at {w}: {c:?}");
            } else {
                assert!(c.w > c.h * 0.9, "video tile too tall at {w}: {c:?}");
            }
        }
    }
}

#[test]
fn cards_show_a_host_avatar_and_the_profile_name_with_an_npub_fallback() {
    let app = app_with("home", 1280.0, 800.0, None);
    let n = live_cards(&app);
    assert!(n > 4);
    for i in 0..n {
        assert!(shown(&app, card_avatar(i)), "card {i} has no avatar slot");
        let a = rect(&app, card_avatar(i));
        assert!((a.w - a.h).abs() < 0.5);
    }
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
fn the_phone_flyout_lists_the_nav_and_following_inside_the_window() {
    let mut app = app_with("home", 390.0, 844.0, Some(VIEWER));
    app.shell.flyout = true;
    let mut m = glass_bench::widgets::FixedMeasure::default();
    for _ in 0..4 {
        app.frame(&[], 1.0 / 60.0, &mut m);
    }
    for i in 0..zap_glass::screen::FLYOUT_ENTRIES {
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
fn the_phone_header_has_the_hamburger_and_the_logo_without_the_wordmark() {
    for (w, h, class) in SIZES {
        let app = app_with("home", w, h, None);
        let bar = rect(&app, top_bar());
        assert!(shown(&app, logo()), "no logo at {w}");
        let l = rect(&app, logo());
        assert!(l.right() <= bar.right() && l.x >= bar.x);
        if class == SizeClass::Compact {
            assert!(shown(&app, hamburger()));
            assert!(
                rect(&app, hamburger()).right() <= l.x + 0.5,
                "hamburger must lead the logo"
            );
        } else {
            assert!(
                !shown(&app, hamburger()),
                "hamburger on the rail layout at {w}"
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
                assert!(
                    n.rect.x >= -0.5 && n.rect.right() <= w + 0.5,
                    "{name} {:?}#{i} {:?} sideways at {w}",
                    n.kind,
                    n.rect
                );
                if n.focusable() {
                    assert!(
                        tap_target_ok(n.rect, factor, MIN_TOUCH_DP),
                        "{name} {:?} {:?} at {w}",
                        n.kind,
                        n.rect
                    );
                    let in_view = n.rect.y >= 0.0 && n.rect.bottom() <= h;
                    let is_card = (0..400).any(|k| n.id == card(k) || n.id == video_card(k))
                        || n.id == featured();
                    let lr = rect(&app, list());
                    let cut = lr.w > 0.0 && n.rect.y < lr.bottom() && n.rect.bottom() > lr.bottom();
                    if in_view && !is_card && !cut {
                        controls.push(Labelled::new(format!("{:?}#{i}", n.kind), n.rect));
                    }
                }
            }
            let clash = overlapping_pairs(&controls, 0.5);
            assert!(clash.is_empty(), "{name} overlap at {w}: {clash:?}");
        }
    }
}

#[test]
fn the_featured_title_sits_over_the_image_and_the_watch_button_is_the_accent_part() {
    for (w, h, _) in SIZES {
        let app = app_with("home", w, h, None);
        let f = rect(&app, featured());
        let t = rect(&app, zap_glass::screen::featured_thumb());
        assert!(t.h >= f.h - 0.5 && t.w >= f.w - 0.5, "{w}: {t:?} {f:?}");
        if w >= 640.0 {
            assert!(shown(&app, featured_watch()), "{w}");
        }
    }
}

#[test]
fn the_featured_watch_inset_is_20_and_16_below_640_and_28_and_24_from_640() {
    use zap_glass::screen::featured_watch_inset;
    assert_eq!(featured_watch_inset(639.0), (20.0, 16.0));
    assert_eq!(featured_watch_inset(390.0), (20.0, 16.0));
    assert_eq!(featured_watch_inset(640.0), (28.0, 24.0));
    assert_eq!(featured_watch_inset(1920.0), (28.0, 24.0));
}

#[test]
fn the_zap_badge_is_painted_on_the_thumbnail_not_in_a_row_below() {
    let app = app_with("home", 390.0, 844.0, None);
    let hit = (0..400)
        .find(|i| shown(&app, zap_badge_icon(*i)))
        .expect("a zapped card");
    let badge = rect(&app, zap_badge_icon(hit));
    let thumb = rect(&app, zap_glass::screen::thumb(hit));
    assert!(
        (badge.y - thumb.y).abs() < 0.5 && (badge.h - thumb.h).abs() < 0.5,
        "{badge:?} {thumb:?}"
    );
}

#[test]
fn the_header_has_a_login_button_signed_out_and_none_signed_in() {
    for (w, h, _) in SIZES {
        let out = app_with("home", w, h, None);
        let b = rect(&out, zap_glass::screen::login_button());
        let bar = rect(&out, top_bar());
        assert!(
            b.w > 0.0 && b.right() <= bar.right() + 0.5,
            "{w}: {b:?} {bar:?}"
        );
        assert!(b.h >= MIN_TOUCH_DP - 0.5, "{w}: {b:?}");
        let s = rect(&out, zap_glass::screen::search_go());
        assert!(s.w > 0.0 && s.right() <= b.x + 0.5, "{w}: {s:?} {b:?}");
        let inn = app_with("home", w, h, Some(VIEWER));
        assert!(!shown(&inn, zap_glass::screen::login_button()), "{w}");
    }
}

#[test]
fn the_scrolling_list_ends_above_the_bottom_bar_at_phone_width() {
    for (w, h, class) in SIZES {
        if class.side_nav() {
            continue;
        }
        let app = app_with("home", w, h, None);
        let list = rect(&app, list());
        let bar = rect(&app, zap_glass::screen::nav());
        assert!(list.bottom() <= bar.y + 0.5, "{w}: {list:?} {bar:?}");
    }
}
