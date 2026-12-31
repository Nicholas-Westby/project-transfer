use super::*;
use crate::control::query::BRIEF;
use crate::model::Os;
use crate::protocol::RemoteCommand;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn offered(computer: (u128, &str), project: (u128, &str), label: &str) -> Offered {
    Offered {
        computer: id(computer.0),
        computer_name: computer.1.into(),
        command: RemoteCommand {
            gated: false,
            project: id(project.0),
            project_name: project.1.into(),
            id: id(7),
            label: label.into(),
            line: "echo $INPUT_WORD".into(),
            description: "Says it.".into(),
            input_types: Vec::new(),
            os: Os::Linux,
            builtin: None,
            app: None,
            chain: None,
        },
    }
}

/// Two computers can share a name, and so can projects: each has an entry
/// of its own, with the id that tells it from the other.
#[test]
fn commands_are_names_under_their_projects_and_computers() {
    let all = [
        offered((1, "Desktop"), (10, "garden"), "Build"),
        offered((1, "Desktop"), (11, "tides"), "Deploy"),
        offered((1, "Desktop"), (10, "garden"), "Test"),
        offered((2, "Desktop"), (10, "garden"), "Build"),
    ];
    let silent = [json!({"computer": "Laptop", "computer_id": id(3), "reason": "It is off."})];
    assert_eq!(
        commands(all.iter(), &silent),
        json!({
            "computers": [
                {"computer": "Desktop", "computer_id": id(1), "projects": [
                    {"project": "garden", "commands": ["Build", "Test"]},
                    {"project": "tides", "commands": ["Deploy"]},
                ]},
                {"computer": "Desktop", "computer_id": id(2), "projects": [
                    {"project": "garden", "commands": ["Build"]},
                ]},
            ],
            "unreachable": ["Laptop"],
        })
    );
    assert_eq!(commands([].iter(), &[]), json!({"computers": []}));
}

/// A name that leads to two of them is a 409 for whoever runs it.
#[test]
fn what_shares_its_name_has_its_id_beside_it() {
    let mut twin = offered((1, "Desktop"), (10, "garden"), "build");
    twin.command.id = id(8);
    let all = [
        offered((1, "Desktop"), (10, "garden"), "Build"),
        twin,
        offered((1, "Desktop"), (10, "garden"), "Test"),
        offered((1, "Desktop"), (11, "tides"), "Test"),
        offered((1, "Desktop"), (12, "Tides"), "Test"),
    ];
    let silent = [json!({"computer": "desktop", "computer_id": id(3), "reason": "It is off."})];
    let projects = json!([
        {"project": "garden", "commands": [
            {"name": "Build", "id": id(7)}, {"name": "build", "id": id(8)}, "Test",
        ]},
        {"project": "tides", "project_id": id(11), "commands": ["Test"]},
        {"project": "Tides", "project_id": id(12), "commands": ["Test"]},
    ]);
    assert_eq!(
        commands(all.iter(), &silent),
        json!({
            "computers": [{"computer": "Desktop", "computer_id": id(1), "projects": projects}],
            "unreachable": [{"computer": "desktop", "computer_id": id(3)}],
        })
    );
}

/// Such a run waits for a person, and for minutes where nobody is there.
#[test]
fn commands_that_need_approval_are_named_once_more() {
    let mut asks = offered((1, "Desktop"), (10, "garden"), "Deploy");
    asks.command.gated = true;
    let all = [offered((1, "Desktop"), (10, "garden"), "Build"), asks];
    let garden = json!({
        "project": "garden", "commands": ["Build", "Deploy"], "gated": ["Deploy"],
    });
    let want = json!({"computers": [{"computer": "Desktop", "projects": [garden]}]});
    assert_eq!(commands(all.iter(), &[]), want);
}

#[test]
fn a_project_nobody_has_may_be_on_a_computer_that_did_not_answer() {
    let ask = Query::read("project=pond", &["project"]).ok().unwrap();
    let answer = |unreachable: Value| {
        let full = json!({"computers": [{"computer": "Desktop", "projects": []}],
            "unreachable": unreachable});
        let reply = list(Reply::json(200, &full), &ask, projects);
        (reply.status, String::from_utf8(reply.body).unwrap())
    };
    let (status, said) = answer(json!([]));
    assert_eq!(status, 404, "{said}");
    let (status, said) = answer(json!([{"computer": "Laptop", "computer_id": id(3)}]));
    assert_eq!(status, 502, "{said}");
    let why = "These paired computers didn't answer, and may have it: Laptop.";
    assert!(said.contains(why), "{said}");
}

#[test]
fn proposals_are_told_by_where_they_stand() {
    let full = json!({
        "id": id(4), "computer": "Desktop", "computer_id": id(1), "state": "waiting",
        "items": [{"kind": "new", "name": "Lint", "state": "waiting"}], "reply": "",
        "asked_now": false, "stdout": "Lint is still waiting.", "unreachable": "It is off.",
    });
    let short = json!({"id": id(4), "computer": "Desktop", "state": "waiting",
        "stdout": "Lint is still waiting.", "unreachable": "It is off."});
    assert_eq!(proposals(&full), short);
    let all = json!({"proposals": [full], "stdout": ""});
    assert_eq!(proposals(&all), json!({"proposals": [short]}));
}

#[test]
fn projects_are_the_names_that_can_go_each_way() {
    let full = json!({
        "computers": [{
            "computer": "Desktop", "computer_id": id(1), "lets_push": true, "lets_pull": false,
            "projects": [
                {"project": "garden", "project_id": id(10), "push": true, "pull": true, "folders": []},
                {"project": "notes", "project_id": id(11), "push": true, "pull": false},
                {"project": "tides", "project_id": id(12), "push": false, "pull": false},
            ],
        }],
        "unreachable": [],
        "projects_folder": "/home/me/Dev",
    });
    let short = json!({"computers": [{"computer": "Desktop", "push": ["garden", "notes"], "pull": ["garden"]}]});
    assert_eq!(projects(&full), short);
}

#[test]
fn groups_are_names_and_a_paired_computers_row_says_whose_it_is() {
    let full = json!({"projects": [{
        "project": "garden", "project_id": id(10), "alphabetical": false,
        "groups": [{"name": "Build > Release", "commands": [
            {"id": id(1), "name": "Deploy", "computer_id": id(5), "computer": "Desktop"},
            {"id": id(2), "name": "Lint", "computer_id": null, "computer": null},
        ]}],
        "ungrouped": [{"id": id(3), "name": "Test"}],
    }]});
    let short = json!({"projects": [{
        "project": "garden",
        "groups": [{"name": "Build > Release", "commands": [
            {"name": "Deploy", "computer": "Desktop"}, "Lint",
        ]}],
        "ungrouped": ["Test"],
    }]});
    assert_eq!(groups(&full), short);
}

#[test]
fn notes_are_told_apart_without_what_they_say() {
    let full = json!({
        "notes": [
            {"id": id(1), "name": "Review", "version": 2, "by": "user", "from": null,
             "sender": null, "at_ms": 5, "text": "Look at the plan.", "files": ["/a"]},
            {"id": id(2), "name": "Plan", "version": 1, "by": "computer", "from": id(9),
             "sender": "Desktop", "at_ms": 5, "text": "Beds.", "files": []},
        ],
        "sent": [{"id": id(3), "computer": "Desktop", "computer_id": id(9), "name": "Beds", "at_ms": 1}],
    });
    let short = json!({
        "notes": [
            {"id": id(1), "name": "Review", "version": 2},
            {"id": id(2), "name": "Plan", "version": 1, "sender": "Desktop"},
        ],
        "sent": [{"id": id(3), "computer": "Desktop", "name": "Beds"}],
    });
    assert_eq!(notes(&full), short);
}

fn list_of(project: &str, name: &str) -> Value {
    json!({"projects": [{"project": name, "project_id": project}]})
}

#[test]
fn a_list_keeps_the_one_project_that_is_asked_for() {
    let takes = ["project", BRIEF];
    let read = |q: &str| Query::read(q, &takes).unwrap_or_else(|_| panic!("{q}"));
    let full = json!({
        "projects": [
            {"project": "garden", "project_id": id(10), "ungrouped": []},
            {"project": "tides", "project_id": id(11), "ungrouped": []},
        ],
    });
    let short = |v: &Value| json!(v["projects"].as_array().unwrap().len());
    let asked = |q: &str| list(Reply::json(200, &full), &read(q), short);
    let body = |r: &Reply| serde_json::from_slice::<Value>(&r.body).unwrap();
    assert_eq!(body(&asked("")), full);
    assert_eq!(body(&asked("brief")), json!(2));
    let tides = json!({"projects": [{"project": "tides", "project_id": id(11), "ungrouped": []}]});
    assert_eq!(body(&asked("project=Tides")), tides);
    assert_eq!(body(&asked(&format!("project={}", id(11)))), tides);
    assert_eq!(body(&asked("project=tides&brief")), json!(1));
    let none = asked("project=pond");
    assert_eq!(none.status, 404);
    assert!(none.why().contains("named `pond`"), "{}", none.why());
    // An error is what it is, however the list was asked for.
    let off = Reply::error(403, "Transfers are off.");
    let same = list(
        Reply::error(403, "Transfers are off."),
        &read("brief"),
        short,
    );
    assert_eq!(same, off);
}

/// Each computer of the list has projects of its own.
#[test]
fn a_project_is_looked_for_on_every_computer() {
    let garden = id(10).to_string();
    let mut full = json!({"computers": [
        list_of(&garden, "garden"),
        list_of(&garden, "The garden"),
        list_of(&id(11).to_string(), "tides"),
    ]});
    let mut by_name = full.clone();
    assert!(only_project(&mut by_name, "garden"));
    let left = |v: &Value| {
        let all = v["computers"].as_array().unwrap().iter();
        all.map(|c| c["projects"].as_array().unwrap().len())
            .collect::<Vec<_>>()
    };
    assert_eq!(left(&by_name), [1, 0, 0]);
    assert!(only_project(&mut full, &garden));
    assert_eq!(left(&full), [1, 1, 0]);
}

#[test]
fn an_answer_is_how_it_ended_and_what_it_says() {
    let ran = json!({
        "command": "Build", "command_id": id(1), "computer": "Desktop", "computer_id": id(2),
        "project": "garden", "project_id": id(3), "exit_code": 0, "stdout": "built\n",
        "stderr": "", "timed_out": false, "truncated": false, "duration_ms": 412,
        "steps": [{"step": "1", "exit_code": 0}],
    });
    assert_eq!(answer(&ran), json!({"exit_code": 0, "stdout": "built\n"}));
    // Cut short, its exit code is null and says so.
    let cut = json!({
        "command": "Build", "exit_code": null, "stdout": "", "stderr": "no\n", "timed_out": true,
        "truncated": true, "error": "The connection was lost.", "lines_left_out": 3,
    });
    let short = json!({
        "exit_code": null, "stderr": "no\n", "timed_out": true, "truncated": true,
        "error": "The connection was lost.", "lines_left_out": 3,
    });
    assert_eq!(answer(&cut), short);
    let compared = json!({
        "computer": "Desktop", "here": true, "same": false, "recorded": true,
        "changed_here": {"count": 1}, "stdout": "Changed: a.txt\n", "truncated": false,
    });
    let short = json!({"same": false, "stdout": "Changed: a.txt\n"});
    assert_eq!(answer(&compared), short);
}

#[test]
fn the_last_lines_stay_and_the_others_are_counted() {
    let of = |most: usize| {
        let mut v = json!({"stdout": "1\n2\n3\n4", "stderr": "a\nb\n", "exit_code": 0});
        last_lines(&mut v, most);
        let text = |k: &str| v[k].as_str().unwrap().to_string();
        let left_out = v.get(LINES_LEFT_OUT).and_then(Value::as_u64);
        (text("stdout"), text("stderr"), left_out)
    };
    let kept = |out: &str, err: &str, left_out| (out.to_string(), err.to_string(), left_out);
    assert_eq!(of(4), kept("1\n2\n3\n4", "a\nb\n", None));
    assert_eq!(of(2), kept("3\n4", "a\nb\n", Some(2)));
    assert_eq!(of(1), kept("4", "b\n", Some(4)));
    assert_eq!(of(0), kept("", "", Some(6)));
    // What was dropped while it ran counts too.
    let mut v = json!({"stdout": "8\n9\n", "stderr": "", LINES_LEFT_OUT: 7});
    last_lines(&mut v, 1);
    assert_eq!(
        (&v["stdout"], &v[LINES_LEFT_OUT]),
        (&json!("9\n"), &json!(8))
    );
}

#[test]
fn a_length_shortens_an_answer_and_leaves_an_error_whole() {
    let reply = || {
        Reply::json(
            200,
            &json!({"exit_code": 0, "stdout": "1\n2\n", "stderr": ""}),
        )
    };
    let read = |r: Reply| serde_json::from_slice::<Value>(&r.body).unwrap();
    assert_eq!(Length::default().of(reply()), reply());
    let last = Length {
        brief: true,
        last_lines: Some(1),
    };
    let short = json!({"exit_code": 0, "stdout": "2\n", LINES_LEFT_OUT: 1});
    assert_eq!(read(last.of(reply())), short);
    let too_soon = || Reply::error(429, "Wait 5 seconds.").after(5);
    assert_eq!(last.of(too_soon()), too_soon());
}
