//! Domain model facade (2.10.42): the former 5,874-line model.rs
//! is split by concern; every public name is re-exported here so
//! existing `crate::model::X` / `hyperliquid_terminal::model::X`
//! paths keep working unchanged.
//!
//! - `market`: ranking, scopes, timeframes, candles, formatting
//! - `ws_trunk`: WS allMids/ctx parsing, funding/OI maths
//! - `dock_geometry`: Dock/window placement geometry
//! - `input_gesture`: keyboard/focus gestures, picker/cursor rules
//! - `anim_math`: animation curves and hold/checking motion

pub mod anim_math;
pub mod candles;
pub mod dock_geometry;
pub mod input_gesture;
pub mod market;
pub mod ripple;
pub mod ws_trunk;

pub use anim_math::*;
pub use candles::*;
pub use dock_geometry::*;
pub use input_gesture::*;
pub use market::*;
pub use ripple::*;
pub use ws_trunk::*;
