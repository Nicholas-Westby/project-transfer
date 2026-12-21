use super::{Fixture, paired};
use crate::protocol::Response;
use crate::scratchpad::{Delivery, Note};

#[test]
fn only_a_live_pairing_can_deliver_valid_notes_and_only_within_its_limit() {
    let f = Fixture::new();
    let sender = Fixture::new();
    let id = paired::id(&sender);
    let key = sender.core.core.shared.identity.fingerprint();
    let submit = |fingerprint: &str, text: &str| {
        let note = Note {
            name: "Reminders".into(),
            text: text.into(),
        };
        f.core
            .runtime
            .as_ref()
            .unwrap()
            .block_on(f.core.core.receive_note(id, fingerprint, note))
    };
    assert!(matches!(submit(&key, "hello"), Response::Refused { .. }));
    paired::pair(&f, &sender, None, None);
    assert!(matches!(submit("old", "hello"), Response::Refused { .. }));
    assert!(matches!(
        submit(&key, "\0"),
        Response::Scratchpad(Delivery::Invalid)
    ));
    assert!(f.core.state().scratchpad.is_empty());
    for _ in 0..10 {
        assert!(matches!(
            submit(&key, "hello"),
            Response::Scratchpad(Delivery::Received(_))
        ));
    }
    assert!(matches!(
        submit(&key, "again"),
        Response::Scratchpad(Delivery::Later(_))
    ));
    assert_eq!(f.core.state().scratchpad.len(), 10);
}
