use zap_glass::theme::{ACCENTS, accented_look, app_theme};

#[test]
fn asking_for_the_theme_again_does_not_build_new_part_tables() {
    let table = |t: &glass_bench::Theme| format!("{:p}", t.parts.names().next().unwrap().as_ptr());
    assert_eq!(table(&app_theme()), table(&app_theme()));
    for accent in ACCENTS {
        let one = accented_look(accent).unwrap().theme;
        let two = accented_look(accent).unwrap().theme;
        assert_eq!(table(&one), table(&two), "{accent}");
    }
}

#[test]
fn the_theme_has_the_zap_stream_numbers() {
    let t = app_theme();
    assert_eq!(t.name, "zap_stream");
    assert!((t.accent.r - 1.0).abs() < 0.01);
    assert!((t.accent.g - 0.690).abs() < 0.01);
    assert_eq!(t.type_scale.bold, 600);
    assert_eq!(t.radii.panel, 16.0);
    assert_eq!(t.radii.card, 12.0);
    assert_eq!(t.spacing.button_height, 44.0);
}

#[test]
fn an_accent_colours_the_primary_parts_and_no_other_colour() {
    let base = app_theme();
    for accent in ACCENTS {
        let t = accented_look(accent).unwrap().theme;
        let primary = t.color("primary").unwrap();
        assert_eq!(t.accent, primary, "{accent}");
        assert_eq!(t.color("primary_bright"), Some(primary), "{accent}");
        assert_eq!(t.parts.get("button").unwrap().fill, Some(primary));
        assert_eq!(t.color("signal"), base.color("signal"), "{accent}");
        assert_eq!(t.parts.names().count(), base.parts.names().count());
    }
}

#[test]
fn an_accent_that_is_not_a_hex_colour_is_refused() {
    for bad in ["", "ffb000", "#ffb00", "#ffb0001", "#gggggg", "#+fb000"] {
        assert!(accented_look(bad).is_err(), "accepted {bad:?}");
    }
}
