//! The order the Organize sheet arranges, until it is saved.

use crate::model::ProjectId;
use crate::model::groups::{CommandOrder, Row};

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub project: ProjectId,
    pub order: CommandOrder,
    pub new_name: String,
    /// The order that was saved when this one began, and how that looked
    /// here: where `order` differs from it, someone has edited it.
    saved: Option<CommandOrder>,
    began: CommandOrder,
}

impl Draft {
    /// Begins from the order `saved` in `project`, which has `rows` now.
    pub fn new(project: ProjectId, saved: Option<&CommandOrder>, rows: &[Row]) -> Draft {
        let mut d = Draft {
            project,
            order: CommandOrder::default(),
            new_name: String::new(),
            saved: None,
            began: CommandOrder::default(),
        };
        d.begin(saved, rows);
        d
    }

    /// Goes back to the order `saved`, without what was edited here.
    pub(super) fn begin(&mut self, saved: Option<&CommandOrder>, rows: &[Row]) {
        self.saved = saved.cloned();
        self.order = saved.cloned().unwrap_or_default();
        self.order.include(rows);
        self.began = self.order.clone();
    }

    /// Keeps up with the rows there are and with the order `saved`, which
    /// a program may change through the control API at any time. Returns
    /// whether it did after someone edited this one, which stays then.
    pub(super) fn follow(&mut self, saved: Option<&CommandOrder>, rows: &[Row]) -> bool {
        self.order.include(rows);
        self.began.include(rows);
        if self.saved.as_ref() == saved {
            return false;
        }
        let edited = self.order != self.began;
        if !edited {
            self.begin(saved, rows);
        }
        edited
    }
}
