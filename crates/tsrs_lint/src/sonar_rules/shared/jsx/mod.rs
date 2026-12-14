//! Shared `SonarJS` JSX helpers ported from `internal/sonar/jsx/`.

pub mod accessibility;
pub mod aria_query;
pub mod is_html_element;
#[expect(
    clippy::module_inception,
    reason = "The module path preserves the upstream Go package and file layout."
)]
pub mod jsx;
pub mod jsx_ast_utils;
pub mod table;
pub mod xhtml_entities;

pub use accessibility::*;
pub use aria_query::*;
pub use is_html_element::*;
pub use jsx::*;
pub use jsx_ast_utils::*;
pub use table::*;
pub use xhtml_entities::*;
