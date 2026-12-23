//! Local revisions are kept apart from the framed, untrusted proposal.
use super::super::{between, command_fields, said, tick_mark, widgets};
use super::item::{Asked, about};
use super::{Seen, text};
use crate::proposals::{Item, ProposalId, Revision, Shown, What, command, fold::Reader};
use crate::remote_commands;
use egui::Ui;

pub fn details(ui: &mut Ui, seen: &mut Seen, key: (ProposalId, usize), name: &str) -> bool {
    let open = seen.expanded.contains(&key);
    let label = if open { "Hide details" } else { "Show details" };
    let r = said::named(ui.button(label), &format!("{label} for {name}"));
    let show = said::expansion(ui.ctx(), r.id).unwrap_or(open ^ r.clicked());
    said::expanded(&r, show);
    if show != open {
        if show {
            seen.expanded.insert(key);
        } else {
            seen.expanded.remove(&key);
        }
        seen.unshown();
    }
    show
}

pub fn editor(
    ui: &mut Ui,
    a: &Asked,
    seen: &mut Seen,
    at: usize,
    item: &Item,
    s: &Shown,
) -> Option<String> {
    let prior = match &item.what {
        What::New(_) | What::NewChain(_) | What::PushFiles | What::PullFiles => None,
        What::Change(c) => command(&a.s.projects, item, c.command),
        What::ChangeChain(c) => command(&a.s.projects, item, c.command),
        _ => return None,
    };
    let key = (a.id, at);
    let open = seen.revisions.contains_key(&key);
    let label = if open { "Discard revision" } else { "Revise" };
    let r = said::named(
        ui.button(label),
        &format!("{label} for {}", about(a.s, item)),
    );
    if r.clicked() {
        seen.unshown();
        if open {
            seen.revisions.remove(&key);
        } else {
            r.scroll_to_me(Some(egui::Align::Min));
            seen.revisions.insert(
                key,
                Revision::new(s, prior.is_some_and(remote_commands::gated)),
            );
        }
    }
    let file_grant = match &item.what {
        What::PushFiles => Some(remote_commands::PUSH_FILES),
        What::PullFiles => Some(remote_commands::PULL_FILES),
        _ => None,
    };
    let Some(draft) = seen.revisions.get_mut(&key) else {
        if let Some(kind) = file_grant {
            widgets::caution(
                ui,
                "Transfers will start without asking again. Choose Revise to require approval each time.",
            );
            between::unasked(ui, a.s, &[a.from], kind);
        }
        return None;
    };
    widgets::muted(ui, "Your revision");
    if let Some(kind) = file_grant {
        tick_mark::checkbox(
            ui,
            &mut draft.gated,
            "Require approval for every remote run",
        );
        widgets::small_muted(
            ui,
            "Approval covers one transfer through this command, including its preview. General push and pull permissions stay separate.",
        );
        widgets::caution(
            ui,
            if draft.gated {
                "Each transfer through this command will need your approval."
            } else {
                "Transfers will start without asking again."
            },
        );
        between::unasked(ui, a.s, &[a.from], kind);
        return draft.check(&item.what, s, &a.s.me.input_types).err();
    }
    let name = a.from_name;
    tick_mark::checkbox(
        ui,
        &mut draft.remote,
        format!("Allow {name} to run this directly"),
    );
    let others = prior
        .and_then(|c| c.remote.as_ref())
        .is_some_and(|r| r.computers.iter().any(|id| *id != a.from));
    if !draft.remote {
        widgets::caution(
            ui,
            "Other computers keep their permissions. A computer allowed to run a chain can still run its steps through that chain.",
        );
    }
    if draft.remote || others {
        tick_mark::checkbox(
            ui,
            &mut draft.gated,
            "Require approval for every remote run",
        );
    }
    let was = s.before.as_ref().map(|before| before.label.as_str());
    if s.chain.is_some() {
        let name = ("Chain name", "Build and publish");
        command_fields::name_box(ui, name, &mut draft.text.label, was);
        command_fields::description_box(ui, &mut draft.text.description, "What this chain does");
        widgets::small_muted(
            ui,
            "Accept saves this name and description with the steps shown above.",
        );
    } else {
        command_fields::command_fields(
            ui,
            &mut draft.text,
            was,
            draft.remote || others,
            &a.s.me.input_types,
        );
        command_fields::local_settings(ui, &mut draft.text);
        widgets::muted(ui, "Script to save");
        let saved = draft.text.tidied();
        text::script(ui, &text::folded(ui, &saved.line, Reader::Shell));
    }
    draft.check(&item.what, s, &a.s.me.input_types).err()
}
