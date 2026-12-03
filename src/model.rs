//! Core document model for Runes.
//!
//! Coordinate system: font units, y pointing **up**, origin on the baseline at
//! the left side bearing. All geometry is stored in `f64` so that large
//! coordinate spaces and interpolation stay precise.

use serde::{Deserialize, Serialize};

use crate::shared::Shared;

mod file;
mod font;
mod geometry;
mod interpolation;
mod master;
mod path;
mod rune;
mod shape;
mod spacing;

pub use file::*;
pub use font::*;
pub use geometry::*;
pub use master::*;
pub use path::*;
pub use rune::*;
pub use shape::*;
pub use spacing::*;

pub const FORMAT_VERSION: u32 = 4;
pub const FILE_EXTENSION: &str = "runes";

#[cfg(test)]
mod tests;
