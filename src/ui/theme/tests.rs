use super::*;
use crate::model::ThemeChoice;

#[test]
fn dark_and_light_keep_their_ground_and_ink() {
    let d = Palette::look(Look::Dark);
    assert_eq!(d.ground, Color32::from_rgb(0x16, 0x1A, 0x1F));
    assert_eq!(d.route, Color32::from_rgb(0x6F, 0xA8, 0xE6));
    let l = Palette::look(Look::Light);
    assert_eq!(l.surface, Color32::WHITE);
    assert_eq!(l.ink, Color32::from_rgb(0x1C, 0x23, 0x2B));
}

#[test]
fn a_palette_is_worked_out_once() {
    let a: *const Palette = Palette::look(Look::Light);
    let b: *const Palette = Palette::look(Look::Light);
    assert_eq!(a, b);
}

#[test]
fn mixing_lands_between_the_two_colors() {
    let m = mix(Color32::BLACK, Color32::WHITE, 0.5);
    assert_eq!(m, Color32::from_rgb(128, 128, 128));
    let d = Palette::look(Look::Dark);
    assert!(d.muted().r() > d.surface.r() && d.muted().r() < d.ink.r());
}

fn frame(ctx: &Context) {
    let mut out = ctx.run_ui(Default::default(), |_| {});
    // Nothing is drawn; its font textures are not needed.
    out.textures_delta.clear();
}

#[test]
fn a_choice_applies_from_the_next_frame_and_palettes_follow_it() {
    let ctx = Context::default();
    install(&ctx);
    frame(&ctx);
    // Nothing chosen yet: egui's theme decides.
    assert_eq!(Palette::of(&ctx), *Palette::look(Look::Dark));
    for choice in ThemeChoice::ALL {
        apply(&ctx, choice);
        frame(&ctx);
        assert_eq!(chosen(&ctx), Some(choice));
        let shown = Look::of(choice, ctx.theme());
        assert_eq!(look(&ctx), shown, "{choice:?}");
        assert_eq!(Palette::of(&ctx), *Palette::look(shown), "{choice:?}");
        // egui draws with the style of the look shown.
        let panel = ctx.global_style().visuals.panel_fill;
        assert_eq!(panel, Palette::look(shown).ground, "{choice:?}");
    }
}

#[test]
fn match_system_follows_the_system_between_dark_and_light() {
    assert_eq!(Look::of(ThemeChoice::System, Theme::Dark), Look::Dark);
    assert_eq!(Look::of(ThemeChoice::System, Theme::Light), Look::Light);
    assert_eq!(Look::of(ThemeChoice::Light, Theme::Dark), Look::Light);
    assert_eq!(Look::of(ThemeChoice::Dark, Theme::Light), Look::Dark);
}

#[test]
fn high_contrast_is_black_and_white_with_a_yellow_accent_and_heavy_lines() {
    for system in [Theme::Dark, Theme::Light] {
        let look = Look::of(ThemeChoice::HighContrast, system);
        let p = Palette::look(look);
        assert_eq!(p.ground, Color32::BLACK);
        assert_eq!(p.surface, Color32::BLACK);
        assert_eq!(p.ink, Color32::WHITE);
        assert_eq!(p.route, hex(0xFFE600));
        assert_eq!(p.outline, Color32::WHITE, "outlines as plain as the ink");
        assert_eq!(p.control, Color32::BLACK, "no grey under controls");
        let f = visuals::form(look);
        assert_eq!((f.outline, f.ring), (2.0, 3.0));
    }
}

#[test]
fn every_theme_but_match_system_has_a_look_of_its_own() {
    let mut seen = Vec::new();
    for choice in ThemeChoice::ALL {
        if choice == ThemeChoice::System {
            continue;
        }
        let look = Look::of(choice, Theme::Dark);
        assert_eq!(
            look,
            Look::of(choice, Theme::Light),
            "{choice:?} follows the system"
        );
        assert!(
            !seen.contains(&look),
            "{choice:?} shows {look:?} as another does"
        );
        seen.push(look);
    }
    assert_eq!(seen.len(), Look::ALL.len());
}

/// Working a palette out adds to the colours a look is given and changes
/// none of them.
#[test]
fn every_look_keeps_the_colours_it_is_given() {
    for look in Look::ALL {
        let p = Palette::look(look);
        let b = palettes::given(look);
        let shown = [
            p.ground, p.surface, p.ink, p.route, p.added, p.changed, p.removed,
        ];
        let given = [
            b.ground, b.surface, b.ink, b.route, b.added, b.changed, b.removed,
        ];
        assert_eq!(shown, given, "{look:?}");
        assert_eq!(p.dark, b.dark, "{look:?}");
    }
}

/// `instance.json` keeps, for a copy of the app that knows only Dark and
/// Light, the one each theme is drawn from: a dark look's is Dark.
#[test]
fn every_theme_is_kept_as_the_one_it_is_drawn_from() {
    for choice in ThemeChoice::ALL {
        let want = match choice {
            ThemeChoice::System => ThemeChoice::System,
            _ if Palette::look(Look::of(choice, Theme::Dark)).dark => ThemeChoice::Dark,
            _ => ThemeChoice::Light,
        };
        assert_eq!(choice.base(), want, "{choice:?}");
    }
}

#[test]
fn cartoon_fills_each_part_and_outlines_everything_in_its_ink() {
    let look = Look::of(ThemeChoice::Cartoon, Theme::Dark);
    let p = Palette::look(look);
    let on = |fill: u32| Paint {
        fill: hex(fill),
        text: p.ink,
    };
    assert_eq!(p.bar(), hex(0xFFD21F));
    assert_eq!(p.list, hex(0x86D0FF));
    assert_eq!(p.strip, hex(0xBDF3C6));
    assert_eq!(
        p.band,
        Some(on(0xFFA8CC)),
        "a pink band under a sheet's title"
    );
    assert_eq!(
        p.header,
        Some(on(0xD9CCFF)),
        "a lavender band under headings"
    );
    assert_eq!(p.primary, on(0xFF8FBF));
    assert_eq!(p.danger, on(0xFF8A65));
    assert_eq!(p.tag, on(0x86E07A));
    assert_eq!(
        p.tick,
        on(0xFFD21F),
        "ticked boxes yellow with a black tick"
    );
    assert_eq!(p.shown, on(0xFFFFFF), "the shown project a white pill");
    assert_eq!(p.row, on(0xFFD3E0), "a ticked row pale pink");
    assert_eq!(p.outline, p.ink);
    let f = visuals::form(look);
    assert_eq!(f.outline, 2.0);
    // Drawn as wide in every state, in whole pixels; focus gets a ring of
    // its own on top (`decor::focus_tests`).
    for ppp in [1.0, 1.25, 1.5, 2.0] {
        let w = visuals::style(look, ppp).visuals.widgets;
        let whole = decor::pixels::whole(f.outline, ppp);
        for state in [w.inactive, w.hovered, w.active, w.open] {
            assert_eq!(state.bg_stroke.width, whole, "at {ppp}x");
        }
    }
}

/// At rest, under the pointer, pressed (and focused) and open, a control
/// has a fill of its own in each, a clear step from the others: a framed
/// control, a row of the list and a filled button, in every look.
#[test]
fn every_state_of_a_control_has_a_fill_of_its_own() {
    for look in Look::ALL {
        let p = Palette::look(look);
        let w = visuals::style(look, 1.0).visuals.widgets;
        let mut each = vec![
            (
                "a control",
                vec![
                    w.inactive.weak_bg_fill,
                    w.hovered.weak_bg_fill,
                    w.active.weak_bg_fill,
                    w.open.weak_bg_fill,
                ],
            ),
            ("a row", vec![p.list, p.clear_hover, p.clear_press]),
        ];
        for (name, paint) in [
            ("the main button", p.primary),
            ("a button that removes", p.danger),
            ("the shown row", p.shown),
            ("a ticked row", p.row),
            ("a ticked box", p.tick),
        ] {
            let [hover, press] = states::of(paint);
            each.push((name, vec![paint.fill, hover, press]));
        }
        for (what, fills) in each {
            for (i, a) in fills.iter().enumerate() {
                for b in &fills[i + 1..] {
                    let r = contrast::ratio(*a, *b);
                    assert!(
                        r >= 1.06,
                        "{look:?}, {what}: {a:?} and {b:?} only {r:.3}:1 apart"
                    );
                }
            }
        }
    }
}

/// The pass a theme is applied in began in the theme before, so it is run
/// again and only the one all in the new theme is shown.
/// egui fades a list's clipped end in its frame's plain fill: across a
/// drawing that is a band of flat colour, so only the calm looks fade.
#[test]
fn only_a_look_that_draws_nothing_fades_a_list_at_its_ends() {
    for look in Look::ALL {
        let fade = visuals::style(look, 1.0).spacing.scroll.fade.strength;
        assert_eq!(fade > 0.0, !look.draws(), "{look:?}");
    }
}

#[test]
fn the_pass_a_theme_is_applied_in_is_run_again() {
    let ctx = Context::default();
    let mut first = true;
    let mut out = ctx.run_ui(Default::default(), |ui| {
        if std::mem::take(&mut first) {
            apply(ui.ctx(), ThemeChoice::Light);
        }
    });
    out.textures_delta.clear();
    assert_eq!(out.platform_output.num_completed_passes, 2);
}
