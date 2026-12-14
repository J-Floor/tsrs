//! Port of `SonarJS` `internal/sonar/equivalence`.

pub mod conditions;
#[expect(clippy::module_inception, reason = "mirrors Go internal/sonar/equivalence/equivalence.go")]
pub mod equivalence;

pub use conditions::*;
pub use equivalence::*;
