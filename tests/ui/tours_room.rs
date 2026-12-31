//! A tour in windows of every size: what a step tells of is in sight, and
//! the guide's player is over none of it.

use super::tour_claims::claims::{Target, Topic};
use super::tours::{click, opened};
use crate::ui_support::a11y::{name as name_of, upright_bars};
use crate::ui_support::pixels::grab;
use crate::ui_support::tours::{ALL, backend, host, start};
use crate::ui_support::{NoPicker, SIZE, SMALLEST, build};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::ui::App;

#[test]
fn the_light_is_on_a_control_in_sight_and_the_player_is_never_over_it() {
    let sizes = [SIZE, SMALLEST, [733., 480.], [550., 360.], [450., 300.]];
    for size in sizes {
        for (name, _) in ALL {
            let (_, mut h) = opened(name, size);
            if h.query_by_label(&format!("Tour · {name}")).is_none() {
                // The two buttons of this sheet take the whole of a narrow row.
                assert_eq!((name, size), ("Preview", [450., 300.]));
                continue;
            }
            start(&mut h, name);
            click(&mut h, "Pause");
            click(&mut h, "Options");
            click(&mut h, "Reduce motion");
            loop {
                h.run_steps(12);
                let title = name_of(&h.get_all_by_role(Role::Heading).last().unwrap());
                let at = format!("{name} at {size:?}, {title:?}");
                let shows = h.state().tour_shows(&h.ctx);
                let [lit, strip] = shows.unwrap_or_else(|| panic!("{at}: no light"));
                assert!(h.ctx.content_rect().contains_rect(lit), "{at}: {lit}");
                assert!(lit.width() >= 12. && lit.height() >= 12., "{at}: {lit}");
                // Of what is too tall for the window, enough shows.
                let hidden = strip.intersect(lit).height().max(0.);
                let shown = lit.height() - hidden;
                assert!(hidden < 3. || shown >= 24., "{at}: {lit} {strip}");
                let mut bars = upright_bars(&h).into_iter();
                assert!(!bars.any(|b| strip.intersects(b)), "{at}: it scrolls");
                let next = h.get_by_label("Next");
                if next.accesskit_node().is_disabled() {
                    break;
                }
                next.click_accesskit();
            }
        }
    }
}

/// Nobody can press a sheet's own buttons during its tour, so in a low
/// window they make room for what it tells of.
#[test]
fn a_low_window_shows_both_ends_of_what_a_step_in_a_sheet_tells_of() {
    let boxes = [
        "Can push to this computer (replaces or deletes files here)",
        "Can pull from this computer (reads files here)",
    ];
    let steps = [
        (Target::ProjectsFolder, ["Projects folder", "Choose folder"]),
        (Target::Look, ["Text size", "200%"]),
        (Target::Checks, ["Check projects for changes", "1 hour"]),
        (Target::Nearby, ["On this network", "Pair"]),
        (Target::Allow, boxes),
        (Target::Remote, ["Remote runs", "Desktop Swift Heron"]),
    ];
    let mut cut = Vec::new();
    for size in [[733., 480.], [550., 360.], [450., 300.]] {
        for (step, ends) in steps {
            let topic = Topic::ALL.iter().find(|t| t.steps().contains(&step));
            let (topic, title) = (topic.unwrap(), step.step().title);
            let name = topic.name();
            let (_, mut h) = opened(name, size);
            start(&mut h, name);
            click(&mut h, "Pause");
            for _ in topic.steps() {
                if h.query_by_label(title).is_none() {
                    click(&mut h, "Next");
                }
            }
            h.get_by_label(title);
            h.run_steps(20);
            let [lit, strip] = h.state().tour_shows(&h.ctx).expect("a light");
            for end in ends {
                // What only holds others, such as the sheet, has no place.
                let all = h.query_all_by_label_contains(end);
                let all = all.filter(|n| n.accesskit_node().bounding_box().is_some());
                let all = all.map(|n| n.rect());
                let whole = |r: egui::Rect| lit.expand(1.).contains_rect(r) && !strip.intersects(r);
                if !all.into_iter().any(whole) {
                    cut.push(format!("{name}, {title}, at {size:?}: {end}"));
                }
            }
        }
    }
    assert!(cut.is_empty(), "{cut:#?}");
}

#[test]
fn a_tour_leaves_no_part_of_the_window_unpainted() {
    let some = [
        ("Projects", SIZE),
        ("Settings", [550., 360.]),
        ("Commands", [450., 300.]),
    ];
    for (name, size) in some {
        let mut h = build(backend(name), Box::new(NoPicker), size, 1., true);
        host(&mut h, name);
        start(&mut h, name);
        assert_eq!(grab(&mut h).unpainted(), 0, "{name} at {size:?}");
    }
}

#[test]
fn a_sheet_scrolls_for_its_tour_and_is_where_it_was_after_it() {
    // In the smaller window the player goes to its top for the last step.
    for (name, size, first) in [
        ("Settings", SMALLEST, "Projects folder"),
        ("Writing a command", [450., 300.], "Label"),
    ] {
        let (_, mut h) = opened(name, size);
        // None once it is scrolled out of sight.
        let place = |h: &Harness<'static, App>| {
            let field = h.query_all_by_label(first).last();
            field.map(|f| f.rect())
        };
        let before = place(&h);
        assert!(before.is_some(), "{name}");
        start(&mut h, name);
        let mut moved = false;
        while !h.get_by_label("Next").accesskit_node().is_disabled() {
            click(&mut h, "Next");
            h.run_steps(20);
            moved |= place(&h) != before;
        }
        assert!(moved, "{name}");
        click(&mut h, "End tour");
        assert_eq!(place(&h), before, "{name}");
    }
}
