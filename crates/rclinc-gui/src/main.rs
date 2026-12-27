//! The graphical interface of rclinc.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> anyhow::Result<()> {
    rclinc_gui::main()
}
