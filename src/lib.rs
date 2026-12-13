//! Runes — a font editor written in Rust.

pub mod app;
pub mod background;
pub mod boolean;
pub mod check;
pub mod clipboard;
pub mod composites;
pub mod demo;
pub mod designspace;
pub mod document;
pub mod drawing;
pub mod edits;
pub mod export;
pub mod fileio;
pub mod filters;
pub mod fontexport;
pub mod fontimport;
pub mod glyphs;
pub mod glyphsets;
pub mod i18n;
pub mod icons;
pub mod model;
pub mod opentype;
pub mod outline;
pub mod pixels;
pub mod plugins;
pub mod proof;
pub mod recovery;
pub mod render;
pub mod serifs;
pub mod shared;
pub mod store;
pub mod testfont;
pub mod theme;
pub mod ufo;
pub mod ui;
pub mod units;
pub mod update;

#[cfg(test)]
mod interaction_tests;
