//! What the server and every display have to agree on: the published programme, the schedule, the position
//! inside a playlist, and the messages between them. No input or output happens here.
pub mod model;
pub mod playback;
pub mod protocol;
pub mod schedule;
pub mod sync;

pub use model::*;
