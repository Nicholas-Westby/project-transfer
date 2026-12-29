//! Sending a note with files to a paired computer, or one in the place of
//! an earlier one. That computer says first whether it takes it.

use super::{Connection, lost};
use crate::manifest::Kind;
use crate::protocol::{Request, Response};
use crate::scratchpad::Note;
use crate::scratchpad::files::Parcel;
use uuid::Uuid;

impl Connection {
    /// What the other computer answers in the end. The note goes in the
    /// place of `replaces`, if there is one. `tell` hears how many bytes of
    /// how many are on their way.
    pub async fn send_note_files(
        &mut self,
        note: Note,
        parcel: &Parcel,
        replaces: Option<Uuid>,
        tell: impl FnMut(u64, u64),
    ) -> anyhow::Result<Response> {
        let ask = Request::ScratchpadFiles {
            note,
            items: parcel.items.clone(),
            replaces,
        };
        match self.request(&ask).await? {
            Response::TakeFiles => {}
            answer => return Ok(answer),
        }
        let both = parcel.items.iter().zip(&parcel.places);
        let files: Vec<_> = both
            .filter_map(|(item, at)| match item.kind {
                Kind::File { size, .. } => Some((at.as_path(), size)),
                _ => None,
            })
            .collect();
        self.send_bytes(&files, "The note wasn't sent.", tell)
            .await?;
        crate::protocol::read_msg(&mut self.stream)
            .await
            .map_err(lost)
    }
}
