#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Small, scriptable entry point for generating the sample document
    // without opening a window.
    if args.first().map(String::as_str) == Some("--write-sample") {
        let path = args
            .get(1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("Runes Sans.runes"));
        let mut doc = runes::document::Document::new(runes::demo::build_demo_font());
        match doc.save_as(&path) {
            Ok(()) => {
                println!("wrote {}", path.display());
                return Ok(());
            }
            Err(error) => {
                eprintln!("could not write {}: {error}", path.display());
                std::process::exit(1);
            }
        }
    }
    if args.first().map(String::as_str) == Some("--help") {
        println!("Runes — font editor\n\nUsage:\n  runes                 open the editor\n  runes --write-sample <path>   write the sample font as .runes");
        return Ok(());
    }
    runes::app::run()
}
