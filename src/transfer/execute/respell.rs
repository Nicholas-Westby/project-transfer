//! The spelling of names that the receiving computer's disk takes for ones it
//! had. Its app changes no more of a name than the case when it writes, so
//! it hears that the old name goes, once what takes its place is there: it
//! then gives that the new one (`Applier::remove`).

use super::window::Counts;
use super::{Run, Side};
use crate::transfer::Op;
use crate::transfer::preview::FolderPreview;
use std::collections::HashSet;

impl Run<'_> {
    /// Before the folder `rel` is made: that the one there under its old
    /// name is a folder of this transfer's too. A Mac's disk can be set up to
    /// tell the two apart. The old one then stays as it is with all that is in
    /// it, for the next transfer to list, rather than go with `respell`.
    pub(super) async fn hold_old(
        &mut self,
        side: &Side,
        fp: &FolderPreview,
        rel: &str,
    ) -> anyhow::Result<()> {
        match fp.renamed.get(rel) {
            Some(old) => self.simple(side, old, Op::MakeDir, Counts::Nothing).await,
            None => Ok(()),
        }
    }

    /// Has what was written over a name there take its new spelling. What
    /// failed, as `failures` from `before` on say, or was left out took no
    /// other's place: there the old name is all there is.
    pub(super) async fn respell(
        &mut self,
        side: &Side,
        fp: &FolderPreview,
        before: usize,
    ) -> anyhow::Result<()> {
        if fp.renamed.is_empty() {
            return Ok(());
        }
        let failed = self.summary.failures[before..].iter();
        let failed: HashSet<String> = failed.map(|f| f.rel.clone()).collect();
        for c in fp.chosen().filter(|c| !failed.contains(c.rel())) {
            if let Some(old) = fp.renamed.get(c.rel()) {
                self.check_cancel()?;
                let op = Op::Remove(c.is_dir());
                self.simple(side, old, op, Counts::Nothing).await?;
            }
        }
        Ok(())
    }
}
