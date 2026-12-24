pub mod automations;
pub mod code_view;
pub mod files;
pub mod glitch;
pub(crate) mod links;
pub mod review;
pub(crate) mod split;
pub mod terminal;

// The registration macro emits a linker section. Keep it outside Automations,
// which forbids unsafe attributes even in macro expansions.
