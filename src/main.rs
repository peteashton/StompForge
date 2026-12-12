#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;

use stompforge::{check, export, model};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `stompforge export project.json outdir` runs without a window.
    if args.first().map(String::as_str) == Some("export") {
        let [_, file, dir] = args.as_slice() else {
            return Err("usage: stompforge export <project.json> <outdir>".into());
        };
        let project: model::Project = serde_json::from_str(&std::fs::read_to_string(file)?)?;
        for i in check::check(&project) {
            println!("{:?}: {}", i.severity, i.message);
        }
        export::export(&project, dir.as_ref(), &export::ExportFile::ALL)?;
        for f in export::ExportFile::ALL {
            println!("wrote {dir}/{}", f.file_name());
        }
        return Ok(());
    }
    app::run(args.first().map(Into::into))?;
    Ok(())
}
