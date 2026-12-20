//! Hyperliquid Terminal core library: Hyperliquid API client, SQLite storage, settings.
//! The GUI (src/main.rs + wall/chart/settings/i18n/theme modules) sits on top.

pub mod api;
pub mod db;
pub mod model;
pub mod settings;
pub mod update;

pub use model::{Candle, Market, Scope};
