//! Writes the permissions of the commands.

const COMMANDS: &[&str] = &["complete", "analyze", "check"];

fn main() {
    tauri_plugin::Builder::new(COMMANDS).build();
}
