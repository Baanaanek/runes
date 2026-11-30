#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--help") {
        println!("Runes — font editor\n\nUsage:\n  runes    open the editor");
        return Ok(());
    }
    runes::app::run()
}
