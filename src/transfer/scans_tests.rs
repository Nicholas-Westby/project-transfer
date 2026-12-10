use super::*;
use crate::manifest::{Entry, compare};

fn script(exec: bool) -> Manifest {
    let kind = Kind::File {
        size: 4,
        mtime_ms: 7,
        exec,
    };
    Manifest {
        entries: vec![Entry {
            rel: "install".into(),
            kind,
        }],
        ..Default::default()
    }
}

#[test]
fn a_script_is_unchanged_next_to_a_copy_on_windows() {
    let (mut mac, mut pc) = (script(true), script(false));
    exec_between(&mut mac, Os::MacOs, Os::MacOs);
    assert_eq!(compare(&mac, &pc).changes.len(), 1, "two Macs keep the bit");
    for m in [&mut mac, &mut pc] {
        exec_between(m, Os::MacOs, Os::Windows);
    }
    assert!(compare(&mac, &pc).changes.is_empty());
}
