//! The brightness engine: the service's single owner of state (A-1.2). It
//! turns levels into DDC/CI writes or Plasma requests and publishes the
//! state document (REQ-MON-004 to REQ-MON-008).

pub mod doc;

pub use doc::Kind;
mod run;

pub use run::{EngineError, EngineHandle, Starter, prepare, start};
