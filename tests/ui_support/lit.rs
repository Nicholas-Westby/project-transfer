//! What a control draws while it is lit (under the pointer, pressed or with
//! the keyboard) against what the last frame drew round it. The box is a
//! known function of where the control is (`project_transfer::ui::lit`, or
//! its own rect), so nothing has to be pointed at to check it.

use super::a11y::{name, nodes};
use super::edges::{Drawn, Thing};
use egui::accesskit::{NodeId, Role};
use egui::{LayerId, Order, Rect, Sense};
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;
use project_transfer::ui::theme::{decor, look, visuals};
use project_transfer::ui::{self, App, Ring};
use std::collections::HashMap;

/// The least room between a lit control and what is not its own, in points.
const AIR: f32 = 1.0;
/// Less than this is a matter of rounding.
const SLACK: f32 = 0.05;

/// A control, and what it draws while it is lit.
#[derive(Clone, Debug)]
struct Control {
    called: String,
    role: Role,
    /// Where it is, and as far as it is in sight.
    whole: Rect,
    rect: Rect,
    /// Its box under the pointer or pressed, and as far as that is in sight.
    boxed: Rect,
    pointed: Rect,
    /// All that its ring reaches, for one the keyboard comes to.
    ringed: Rect,
    /// All of its box and what would cut that off, where the control says
    /// so.
    cut: Option<(Rect, Rect)>,
    /// Its ring goes round things that are not its own, as round a text
    /// that scrolls.
    hollow: bool,
}

impl Control {
    /// Whether `t` is part of what the control draws itself. `line` says
    /// that it is one part of a line that lights up as a whole.
    fn owns(&self, t: &Thing, line: bool) -> bool {
        // Text reaches a little past the room it is given.
        let in_it = |a: Rect, b: Rect| a.expand(1.0).contains_rect(b);
        let named = t.kind == "text" && self.called.contains(t.what.trim_end_matches('…'));
        let lit = in_it(self.pointed, t.at);
        lit && (line || named || in_it(t.whole, self.pointed))
            || !self.hollow && in_it(self.rect, t.at)
    }
}

/// All that the ring reaches that shows now, round the control with the
/// keyboard or the line of a list the keys act on.
fn ring_shown(h: &Harness<'static, App>) -> Option<Rect> {
    let ctx = &h.ctx;
    let id = ctx.memory(|m| m.focused())?;
    let reach = decor::ring_reach(look(ctx), ctx.pixels_per_point());
    if let Some(l) = ui::lit(ctx, id) {
        let heavy = reach > 0.0 && l.ring != Ring::Own;
        return Some(l.at.expand(if heavy { decor::PAST_BOX } else { 0.0 }));
    }
    let at = ctx.viewport(|v| v.prev_pass.widgets.get(id).map(|w| w.rect))?;
    Some(at.expand(reach))
}

/// Whether `t` is a line of the ring that reaches `all`.
fn is_ring(t: &Thing, all: Rect) -> bool {
    let (outside, inside) = (all.expand(0.5), t.whole.expand(5.0));
    t.kind == "frame" && outside.contains_rect(t.whole) && inside.contains_rect(all)
}

/// The controls that can be pointed at or have the keyboard: those of what
/// is on top, as a sheet takes everything from the window under it.
fn controls(h: &Harness<'static, App>, drawn: &Drawn) -> Vec<Control> {
    let ctx = &h.ctx;
    let widgets = ctx.viewport(|v| v.prev_pass.widgets.clone());
    let told: HashMap<NodeId, (Role, String)> = nodes(h)
        .iter()
        .map(|n| {
            (
                n.accesskit_node().locate().0,
                (n.accesskit_node().role(), name(n)),
            )
        })
        .collect();
    let reach = decor::ring_reach(look(ctx), ctx.pixels_per_point());
    let stops = |s: Sense| s.senses_click() || s.is_focusable();
    let on = |layer: LayerId| {
        let lit = |w: &egui::WidgetRect| {
            let seen = w.enabled && w.visible && w.interact_rect.is_positive();
            let (role, called) = told
                .get(&w.id.accesskit_id())
                .filter(|_| seen && stops(w.sense))?;
            // Text that can be selected takes clicks too, and what is round
            // a sheet takes them all: neither draws anything for it.
            let quiet = matches!(role, Role::Label | Role::Heading | Role::GenericContainer);
            // The line the keys act on lights up for its list, and a picture
            // to click never does.
            let other = matches!(
                role,
                Role::ScrollBar | Role::Splitter | Role::List | Role::Image
            );
            if other || quiet && !w.sense.is_focusable() {
                return None;
            }
            let hollow = *role == Role::ScrollView;
            let noted = ui::lit(ctx, w.id);
            let small = match noted.map(|l| l.ring) {
                Some(Ring::Heavy) => box_before(w.rect, drawn),
                Some(_) => None,
                None => underlined(w.rect, drawn),
            };
            let (boxed, pointed) = match (small, noted) {
                // Its frame goes a point past its own rect.
                (Some(small), _) => (small, small.intersect(w.interact_rect.expand(1.0))),
                (None, Some(l)) => (l.at, l.at.intersect(l.clip)),
                (None, None) => (w.rect, w.interact_rect),
            };
            let ringed = match noted {
                _ if !w.sense.is_focusable() || reach == 0.0 => pointed,
                Some(l) if l.ring == Ring::Own => pointed,
                Some(l) => pointed.union(rung(l.at, l.at.intersect(l.clip), decor::PAST_BOX)),
                None => pointed.union(rung(w.rect, w.interact_rect, reach)),
            };
            // A look without heavy rings draws the small box alone.
            let cut = noted.filter(|_| small.is_none() || reach > 0.0);
            Some(Control {
                called: called.clone(),
                role: *role,
                whole: w.rect,
                rect: w.interact_rect,
                boxed,
                pointed,
                ringed,
                cut: cut.map(|l| (l.at, l.clip)),
                hollow,
            })
        };
        widgets.get_layer(layer).filter_map(lit).collect::<Vec<_>>()
    };
    let works = |l: &LayerId| ctx.memory(|m| m.allows_interaction(*l)) && l.order != Order::Tooltip;
    let mut layers = vec![LayerId::background()];
    layers.extend(ctx.memory(|m| m.layer_ids().collect::<Vec<_>>()));
    let on_top = layers.into_iter().rev().filter(works).map(on);
    on_top
        .into_iter()
        .find(|all| !all.is_empty())
        .unwrap_or_default()
}

/// Where a tooltip shows.
fn tooltips(h: &Harness<'static, App>) -> Vec<Rect> {
    h.ctx.memory(|m| {
        let shown = m.layer_ids().filter(|l| l.order == Order::Tooltip);
        let shown = shown.filter(|l| m.areas().is_visible(l));
        shown.filter_map(|l| m.area_rect(l.id)).collect()
    })
}

/// The box or the circle at the start of the checkbox or radio button at
/// `rect`: that alone lights up, not the words after it.
fn box_before(rect: Rect, drawn: &Drawn) -> Option<Rect> {
    let small = |t: &&Thing| {
        let r = t.whole;
        t.kind != "text"
            && (r.left() - rect.left()).abs() < 2.5
            && r.width() < 24.0
            && rect.y_range().contains(r.center().y)
    };
    drawn.things.iter().find(small).map(|t| t.whole)
}

/// The text of a control that is nothing but its text, such as a name to
/// click: it is underlined, within the height of its line, and has no box.
fn underlined(rect: Rect, drawn: &Drawn) -> Option<Rect> {
    let same = |t: &&Thing| {
        let off = (t.whole.min - rect.min)
            .abs()
            .max((t.whole.max - rect.max).abs());
        t.kind == "text" && off.max_elem() < 3.0
    };
    let text = drawn.things.iter().find(same)?;
    Some(text.whole.shrink2(egui::vec2(0.0, AIR)))
}

/// Where a ring round `rect` reaches that is drawn `reach` outside it, but
/// not along a side its scrolling area cuts off, of which `seen` is left.
fn rung(rect: Rect, seen: Rect, reach: f32) -> Rect {
    let by = |cut: bool| if cut { 0.0 } else { reach };
    let (r, s) = (rect, seen);
    Rect::from_min_max(
        s.min - egui::vec2(by(s.left() > r.left()), by(s.top() > r.top())),
        s.max + egui::vec2(by(s.right() < r.right()), by(s.bottom() < r.bottom())),
    )
}

/// Where the control named `label` says it lights up.
pub fn box_of(h: &Harness<'static, App>, label: &str) -> Rect {
    let all = nodes(h);
    let node = all.iter().find(|n| name(n) == label);
    let id = node.expect(label).accesskit_node().locate().0;
    let widgets = h.ctx.viewport(|v| v.prev_pass.widgets.clone());
    let mut ids = widgets.layers().flat_map(|(_, all)| all).map(|w| w.id);
    let id = ids.find(|w| w.accesskit_id() == id).expect(label);
    ui::lit(&h.ctx, id).expect(label).at
}

/// Every control of the screen `h`, called `screen`, whose box while it is
/// lit touches, lies over or is cut off by something that isn't its own.
pub fn faults(h: &Harness<'static, App>, screen: &str) -> Vec<String> {
    let ppp = h.ctx.pixels_per_point();
    let look = look(&h.ctx);
    let ring = visuals::widths(&visuals::form(look), ppp)[2];
    let mut drawn = Drawn::of(&h.output().shapes, !look.draws());
    // What says more about the control that is lit goes over what it likes.
    for tip in tooltips(h) {
        drawn
            .things
            .retain(|t| !tip.expand(1.0).contains_rect(t.whole));
    }
    let all = controls(h, &drawn);
    let keyboard = ring_shown(h);
    // A check that sees nothing finds nothing.
    assert!(!all.is_empty(), "{screen} has no control");
    assert!(drawn.things.len() > 4, "{screen} shows nothing");
    let mut out = Vec::new();
    for (n, c) in all.iter().enumerate() {
        // Inside a ring that goes round something there is room for it.
        let within = c.ringed.shrink(ring + AIR - SLACK);
        let near = |at: Rect| at.expand(AIR - SLACK);
        let touches =
            |at: Rect| near(c.ringed).intersects(at) && !(c.hollow && within.contains_rect(at));
        let mut found: Vec<(&str, String, Rect)> = Vec::new();
        let line = all.iter().filter(|o| o.pointed == c.pointed).count() > 1;
        for t in &drawn.things {
            let touched = match keyboard.filter(|ring| is_ring(t, *ring)) {
                // One control has the keyboard: a ring goes as another gets
                // it, and what is part of a line stands inside the line's.
                Some(ring) => {
                    let pointed = near(c.pointed).intersects(t.at);
                    pointed && !c.hollow && !ring.contains_rect(c.boxed)
                }
                None => touches(t.at),
            };
            if touched && !c.owns(t, line) && !drawn.hidden(t, near(c.ringed)) {
                found.push((t.kind, t.what.clone(), t.at));
            }
        }
        for (m, o) in all.iter().enumerate() {
            // Two parts of one line share its box, and a control may lie
            // well inside another one's.
            let inside = |a: Rect, b: Rect| a.shrink(AIR - SLACK).contains_rect(b);
            let shared = c.boxed == o.boxed || inside(c.boxed, o.boxed) || inside(o.boxed, c.boxed);
            let apart = n == m || o.hollow || !c.hollow && shared;
            if !apart && touches(o.pointed) {
                found.push(("box", o.called.clone(), o.pointed));
            }
        }
        if let Some((l, clip)) = c.cut {
            let cut = |all: f32, own: f32, most: f32| all > most && own <= SLACK;
            let r = c.whole;
            let sideways = cut(clip.left() - l.left(), clip.left() - r.left(), SLACK)
                || cut(l.right() - clip.right(), r.right() - clip.right(), SLACK);
            // Where a list is scrolled to, a line may stand right at its end.
            let most = AIR + SLACK;
            let upright = cut(clip.top() - l.top(), clip.top() - r.top(), most)
                || cut(l.bottom() - clip.bottom(), r.bottom() - clip.bottom(), most);
            if sideways {
                found.push(("cut sideways", String::new(), clip));
            }
            if upright {
                found.push(("cut upright", String::new(), clip));
            }
        }
        let mut kinds: Vec<&str> = Vec::new();
        for (kind, what, at) in found {
            if !kinds.contains(&kind) {
                kinds.push(kind);
                out.push(format!(
                    "{screen}|{:?}|{}|{kind}|{what}|{:?}|{at:?}|{:?}",
                    c.role, c.called, c.ringed, c.rect
                ));
            }
        }
    }
    out
}
