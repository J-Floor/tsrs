//! The J-OS runner (`tsrs-lint jos`): ports of the J-OS lint-typed unit tests it replaces, and end-to-end runs of the
//! binary on fixture repositories.

mod cli;
mod collate;
mod directives;
mod findings;
mod glob;
mod oxlint;
mod position;
mod resolve;
mod scope;
