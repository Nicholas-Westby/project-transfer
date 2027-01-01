use crate::model::{Command, Folder, Os, Permissions, Project, SharedCommand};
use crate::protocol::{
    FolderScan, ProjectSummary, Reachable, RemoteCommand, RemoteFolder, RemoteProject, Request,
    Response,
};
use std::collections::HashMap;
use uuid::Uuid;

/// `name` as another computer may send it: turned around, with what
/// shows nothing and on two lines.
fn odd(name: &str) -> String {
    format!("\u{202E}{name}\u{200B}\n")
}

fn command(label: &str) -> Command {
    Command {
        id: Uuid::new_v4(),
        label: label.into(),
        line: "make \u{200B}all".into(),
        description: "Builds\nit".into(),
        input_types: Vec::new(),
        created_on: Os::MacOs,
        updated_at_ms: 1,
        deleted: false,
        chain: None,
        confirm: false,
        minimum_s: None,
        last_run_hash: None,
        linked_to: None,
        remote: None,
    }
}

fn shared_command(label: &str) -> SharedCommand {
    let c = command(label);
    SharedCommand {
        local: None,
        id: c.id,
        label: c.label,
        line: c.line,
        description: c.description,
        input_types: Vec::new(),
        created_on: Os::MacOs,
        updated_at_ms: 1,
        deleted: false,
    }
}

fn project(name: &str, folder: &str) -> Project {
    let id = Uuid::new_v4();
    Project {
        id: Uuid::new_v4(),
        name: name.into(),
        folders: vec![Folder {
            id,
            name: folder.into(),
            local_path: None,
        }],
        primary: id,
        commands: vec![command(&odd("Build"))],
        last_transfer: None,
        description: Default::default(),
    }
}

fn start(id: Uuid) -> String {
    id.simple().to_string()[..8].to_string()
}

#[test]
fn a_hello_names_the_computer_plainly_either_way() {
    let id = Uuid::new_v4();
    let hello = Request::Hello {
        id,
        name: odd("Desk"),
        version: 5,
        port: 4000,
        addrs: Vec::new(),
        via: None,
    };
    let Request::Hello { name, .. } = hello.made_plain() else {
        panic!("not a hello");
    };
    assert_eq!(name, "Desk");
    let answer = Response::Hello {
        id,
        name: "\u{200B}\u{2066}".into(),
        version: 5,
    };
    let Response::Hello { name, .. } = answer.made_plain(None) else {
        panic!("not a hello");
    };
    assert_eq!(name, format!("Unnamed computer {}", start(id)));
}

#[test]
fn a_status_names_projects_computers_and_commands_plainly() {
    let (p, c, laptop) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let status = Response::Status {
        allows: Permissions::default(),
        projects: vec![ProjectSummary {
            id: p,
            name: odd("Garden"),
        }],
        reachable: vec![Reachable {
            id: laptop,
            name: odd("Laptop"),
        }],
        remote_commands: Some(vec![RemoteCommand {
            gated: false,
            project: p,
            project_name: odd("Garden"),
            id: c,
            label: "\u{FEFF}".into(),
            line: "make \u{200B}all".into(),
            description: "Builds\nit".into(),
            input_types: Vec::new(),
            os: Os::Linux,
            builtin: None,
            app: None,
            chain: None,
        }]),
        proposals: true,
        notifications: true,
        scratchpad: true,
        run_events: true,
        command_groups: true,
        scratchpad_files: true,
        scratchpad_replace: true,
        proposal_options: true,
        proposal_reasons: true,
        proposal_projects: true,
        proposal_preferences: "No Python.\u{202E}\r\nShort\u{7} names.\n\n".into(),
        pictures: true,
        continuous: false,
    };
    let Response::Status {
        projects,
        reachable,
        remote_commands,
        proposal_preferences,
        ..
    } = status.made_plain(Some(&Request::Status))
    else {
        panic!("not a status");
    };
    assert_eq!(projects[0].name, "Garden");
    assert_eq!(reachable[0].name, "Laptop");
    assert_eq!(proposal_preferences, "No Python.\nShort names.");
    let offered = &remote_commands.unwrap()[0];
    assert_eq!(offered.project_name, "Garden");
    assert_eq!(offered.label, format!("Unnamed command {}", start(c)));
    // The text it runs and what it is for are not names.
    assert_eq!(offered.line, "make \u{200B}all");
    assert_eq!(offered.description, "Builds\nit");
}

#[test]
fn a_project_answer_names_the_project_it_was_asked_about_and_its_folders() {
    let asked = Uuid::new_v4();
    let folder = Uuid::new_v4();
    let info = RemoteProject {
        name: "\u{200B}".into(),
        folders: vec![RemoteFolder {
            id: folder,
            name: odd("app"),
            path: Some("/Users/jo/a\u{200B}pp".into()),
            home_hint: Some("Dev/a\u{200B}pp".into()),
            shown: Some("~/a\u{200B}pp".into()),
        }],
        primary: folder,
        description: Default::default(),
        last_with_you: false,
    };
    let ask = Request::ProjectInfo { project: asked };
    let Response::ProjectInfo(Some(info)) =
        Response::ProjectInfo(Some(info)).made_plain(Some(&ask))
    else {
        panic!("not a project answer");
    };
    assert_eq!(info.name, format!("Unnamed project {}", start(asked)));
    let f = &info.folders[0];
    assert_eq!(f.name, "app");
    // Places are where things are: never changed.
    assert_eq!(f.path.as_deref(), Some("/Users/jo/a\u{200B}pp"));
    assert_eq!(f.home_hint.as_deref(), Some("Dev/a\u{200B}pp"));
    assert_eq!(f.shown.as_deref(), Some("~/a\u{200B}pp"));
}

#[test]
fn commands_another_computer_sends_or_answers_with_have_plain_names() {
    let ask = Request::ExchangeCommands {
        project: Uuid::new_v4(),
        commands: vec![command(&odd("Build"))],
        shared: Some(vec![shared_command(&odd("Lint"))]),
    };
    let Request::ExchangeCommands {
        commands, shared, ..
    } = ask.made_plain()
    else {
        panic!("not an exchange");
    };
    assert_eq!(commands[0].label, "Build");
    assert_eq!(commands[0].line, "make \u{200B}all");
    assert_eq!(shared.unwrap()[0].label, "Lint");
    let answer = Response::CommandsWithShared {
        commands: vec![command(&odd("Test"))],
        shared: vec![shared_command(&odd("Lint"))],
    };
    let Response::CommandsWithShared { commands, shared } = answer.made_plain(None) else {
        panic!("not commands");
    };
    assert_eq!((&*commands[0].label, &*shared[0].label), ("Test", "Lint"));
    let Response::Commands(commands) =
        Response::Commands(vec![command(&odd("Test"))]).made_plain(None)
    else {
        panic!("not commands");
    };
    assert_eq!(commands[0].label, "Test");
}

/// A scan and the push after it work out the same place for a new folder,
/// from the same names.
#[test]
fn a_scan_and_a_pushed_project_name_their_project_and_folders_alike() {
    let p = project(&odd("Garden"), &odd("app"));
    let scan = Request::Manifest {
        project: p.id,
        folder: p.primary,
        ignore: Default::default(),
        folder_name: p.folders[0].name.clone(),
        project_name: p.name.clone(),
        multi_folder: false,
        from_os: None,
        home_hint: Some("Dev/a\u{200B}pp".into()),
        name_ignored_dirs: true,
        want_baseline: false,
        check: false,
        pass: None,
        quick: false,
        bound: false,
    };
    let Request::Manifest {
        folder_name,
        project_name,
        home_hint,
        ..
    } = scan.made_plain()
    else {
        panic!("not a scan");
    };
    assert_eq!((&*project_name, &*folder_name), ("Garden", "app"));
    assert_eq!(home_hint.as_deref(), Some("Dev/a\u{200B}pp"));
    let push = Request::BeginPush {
        project: p.clone(),
        folder: p.primary,
        expected_path: "/Users/jo/Dev/a\u{200B}pp".into(),
        home_hints: HashMap::new(),
        only: false,
        pass: None,
        bound: false,
        own_times: false,
    };
    let Request::BeginPush {
        project,
        expected_path,
        ..
    } = push.made_plain()
    else {
        panic!("not a push");
    };
    assert_eq!(
        (&*project.name, &*project.folders[0].name),
        ("Garden", "app")
    );
    assert_eq!(project.commands[0].label, "Build");
    assert_eq!(expected_path, "/Users/jo/Dev/a\u{200B}pp");
    let sync = Request::SyncProject {
        project: p,
        home_hints: HashMap::new(),
    };
    let Request::SyncProject { project, .. } = sync.made_plain() else {
        panic!("not a sync");
    };
    assert_eq!(
        (&*project.name, &*project.folders[0].name),
        ("Garden", "app")
    );
}

#[test]
fn what_is_not_a_name_arrives_as_it_was_sent() {
    let put = Request::PutFile {
        rel: "notes/\u{202E}txt.exe".into(),
        size: 1,
        mtime_ms: 1,
        exec: false,
    };
    assert_eq!(put.clone().made_plain(), put);
    let scan = Response::Manifest(Box::new(FolderScan {
        manifest: Default::default(),
        path: "/Users/jo/\u{200B}app".into(),
        exists: true,
        set_up: true,
        os: Os::MacOs,
        baseline: None,
        baseline_at: None,
    }));
    assert_eq!(scan.clone().made_plain(None), scan);
    let refused = Response::Refused {
        reason: "No.\nReally.".into(),
    };
    assert_eq!(refused.clone().made_plain(None), refused);
}

/// A command deleted there travels with none of its text and stays so:
/// only a live one with no name that shows gets one, to tell it apart.
#[test]
fn a_deleted_command_keeps_its_empty_name() {
    let (mut gone, mut gone_too) = (command(""), shared_command(""));
    (gone.deleted, gone_too.deleted) = (true, true);
    let unnamed = command("\u{200B}");
    let id = unnamed.id;
    let commands = vec![gone, unnamed];
    let ask = Request::ExchangeCommands {
        project: id,
        commands,
        shared: Some(vec![gone_too]),
    };
    let Request::ExchangeCommands {
        commands, shared, ..
    } = ask.made_plain()
    else {
        panic!("not an exchange");
    };
    assert_eq!((&*commands[0].label, &*shared.unwrap()[0].label), ("", ""));
    assert_eq!(commands[1].label, format!("Unnamed command {}", start(id)));
}
