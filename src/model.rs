//! Domain model facade (2.10.42): the former 5,874-line model.rs
//! is split by concern; every public name is re-exported here so
//! existing `crate::model::X` / `hyperliquid_terminal::model::X`
//! paths keep working unchanged.
//!
//! - `market`: ranking, scopes, timeframes, candles, formatting
//! - `orderflow_parse`: footprint/book maths, BN/OKX/Lighter parsers
//! - `dock_geometry`: Dock/window placement geometry
//! - `input_gesture`: keyboard/focus gestures, picker/cursor rules
//! - `anim_math`: animation curves and orb/hold motion
//! - `smart_money`: smart-money address tracking (2.10.42)

pub mod anim_math;
pub mod candles;
pub mod data_cards;
pub mod dock_geometry;
pub mod input_gesture;
pub mod market;
pub mod orderflow_parse;
pub mod smart_money;

pub use anim_math::*;
pub use candles::*;
pub use data_cards::*;
pub use dock_geometry::*;
pub use input_gesture::*;
pub use market::*;
pub use orderflow_parse::*;
pub use smart_money::*;
