//! Lets tests fail or kill the process between the steps of a change that must be all or nothing.

use crate::Result;

/// Marks the end of a step. Does nothing outside the tests of this crate.
#[cfg(not(test))]
#[expect(clippy::unnecessary_wraps, reason = "it fails in tests")]
pub(crate) const fn checkpoint(_step: &str) -> Result<()> {
    Ok(())
}

#[cfg(test)]
pub(crate) use tests::checkpoint;

#[cfg(test)]
pub(crate) mod tests {
    use std::{cell::Cell, io, process};

    use super::Result;

    #[derive(Debug, Clone, Copy)]
    pub(crate) enum Fault {
        /// This step fails.
        Fail(&'static str),
        /// The process dies at this step, without cleaning up.
        Kill(&'static str),
    }

    thread_local! {
        static FAULT: Cell<Option<Fault>> = const { Cell::new(None) };
    }

    /// Plans what goes wrong in this thread from now on.
    pub(crate) fn plan(fault: Option<Fault>) {
        FAULT.set(fault);
    }

    pub(crate) fn checkpoint(step: &str) -> Result<()> {
        match FAULT.get() {
            Some(Fault::Fail(planned)) if planned == step => {
                Err(io::Error::other("injected failure").into())
            }
            Some(Fault::Kill(planned)) if planned == step => process::abort(),
            _ => Ok(()),
        }
    }
}
