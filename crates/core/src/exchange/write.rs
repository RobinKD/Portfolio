//! Prepares an import.

use super::{choices::Choices, plan::Plan, source::ImportFile};
use crate::{Result, Store};

impl Store {
    /// What importing the file with these choices would do. Changes nothing.
    pub fn plan_import(&self, file: &ImportFile, choices: &Choices) -> Result<Plan> {
        Plan::of(file, choices, &*self.connection.unchecked_transaction()?)
    }
}
