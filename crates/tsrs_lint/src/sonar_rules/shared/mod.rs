//! Shared `SonarJS` core foundation ported from `internal/sonar/`.
//!
//! Owned by Wave 1 Batch 3 and consumed directly by Wave 2 Batches 4–6.

pub mod ancestor;
pub mod ast;
pub mod aws;
pub mod cache;
pub mod calltodeclaration;
pub mod collection;
pub mod dependencies;
pub mod equivalence;
pub mod estree;
pub mod jsx;
pub mod location;
pub mod module;
pub mod module_ts;
pub mod numbers;
pub mod offsets;
pub mod parser_services;
pub mod reaching_definitions;
pub mod regex;
pub mod scope;
pub mod scope_builder;
pub mod scslre;
pub mod secrets;
pub mod testing;
pub mod testinglibrary;
pub mod type_helpers;
pub mod type_origin;

pub use ancestor::*;
pub use ast::*;
pub use collection::*;
pub use dependencies::*;
pub use estree::*;
pub use location::*;
pub use module::*;
pub use module_ts::*;
pub use numbers::*;
pub use offsets::*;
pub use parser_services::*;
pub use reaching_definitions::*;
pub use scope::*;
pub use type_helpers::*;
pub use type_origin::*;
