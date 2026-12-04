//! What `zreg validate --pr` asks GitHub: the library's [`GitHub`] questions, plus the
//! labels on the change (who applied each and when) and the files it changes.
//!
//! - `--github api` asks the REST API with `GITHUB_TOKEN` ([`api::Api`]).
//! - `--github <fixture.json>` reads the same answers from a file ([`fixture::Fixture`]),
//!   for tests and local simulation.

pub mod api;
pub mod fixture;
pub mod time;
pub mod transport;

use zaun_registry::Diagnostic;
use zaun_registry::validate::{GitHub, Label};

use crate::fail::Fail;
use crate::validate::event::Facts;

/// GitHub as `validate --pr` needs it.
pub trait Source: GitHub {
    /// Every label on the change now, with who applied it last and when.
    ///
    /// # Errors
    /// `E-FETCH` when GitHub does not answer.
    fn labels(&self) -> Result<Vec<Label>, Diagnostic>;

    /// The paths the change touches (both names of a rename), when known.
    ///
    /// # Errors
    /// `E-FETCH` when GitHub does not answer.
    fn changed_files(&self) -> Result<Option<Vec<String>>, Diagnostic>;
}

/// The source `spec` names: `api`, or a fixture file.
pub fn open(spec: &str, facts: &Facts) -> Result<Box<dyn Source>, Fail> {
    if spec == "api" {
        let token = std::env::var("GITHUB_TOKEN")
            .ok()
            .filter(|t| !t.trim().is_empty())
            .ok_or_else(|| {
                Fail::usage("--github api needs the GITHUB_TOKEN environment variable; to simulate a pull request locally, pass --github <fixture.json> instead (see the zreg README)")
            })?;
        let http = transport::Http::new(transport::API, token);
        return Ok(Box::new(api::Api::new(http, facts)?));
    }
    Ok(Box::new(fixture::Fixture::read(
        std::path::Path::new(spec),
        facts,
    )?))
}
