use zap_glass::theme::{ACCENTS, THEME_TOML, accented_look, app_theme, load_theme};

#[test]
fn asking_for_the_theme_again_does_not_read_it_again() {
    let first = |t: &glass_bench::Theme| t.parts.names().next().unwrap().as_ptr();
    let table = |t: &glass_bench::Theme| format!("{:p}", first(t));
    assert_eq!(table(&app_theme()), table(&app_theme()));
    for accent in ACCENTS {
        let one = accented_look(accent).unwrap().theme;
        let two = accented_look(accent).unwrap().theme;
        assert_eq!(table(&one), table(&two), "{accent}");
    }
}

#[test]
fn shipped_theme_file_loads_with_the_zap_stream_numbers() {
    let t = load_theme(THEME_TOML).unwrap();
    assert_eq!(t.name, "zap_stream");
    assert!((t.accent.r - 1.0).abs() < 0.01);
    assert!((t.accent.g - 0.690).abs() < 0.01);
    assert_eq!(t.type_scale.bold, 600);
    assert_eq!(t.radii.panel, 16.0);
    assert_eq!(t.radii.card, 12.0);
    assert_eq!(t.spacing.button_height, 44.0);
}

#[test]
fn theme_file_fails_on_an_unknown_key() {
    for bad in [
        "[tokens.type_scale]\nnope = 1.0\n",
        "[tokens.nosuch]\ntab = 1.0\n",
        "[colors]\nsparkle = \"#fff\"\n",
        "[panel.frame]\nsparkle = 1.0\n",
        "[nosuch.frame]\nradius = 1.0\n",
        "[panel]\nsparkle = 1.0\n",
    ] {
        assert!(load_theme(bad).is_err(), "accepted {bad:?}");
    }
}

#[test]
fn shipped_theme_file_has_no_unknown_key() {
    let mut doc: toml::Table = THEME_TOML.parse().unwrap();
    doc.entry("tokens")
        .or_insert_with(|| toml::Value::Table(Default::default()))
        .as_table_mut()
        .unwrap()
        .insert("bogus".into(), toml::Value::Boolean(true));
    assert!(load_theme(&doc.to_string()).is_err());
}
