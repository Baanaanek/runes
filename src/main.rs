#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let argument = std::env::args_os().nth(1);
    if argument
        .as_ref()
        .is_some_and(|argument| argument == "--help")
    {
        println!("Runes — font editor\n\nUsage:\n  runes [FILE]    open the editor, with a .runes file, font or UFO");
        return Ok(());
    }
    runes::app::run(argument.map(PathBuf::from))
}
