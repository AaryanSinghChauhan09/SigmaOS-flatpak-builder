#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-fpb — flatpak manifest CLI.
//!
//! Usage:
//!   sigmaos-fpb show <manifest.json>
//!   sigmaos-fpb validate <manifest.json>
//!   sigmaos-fpb modules <manifest.json>
//!   sigmaos-fpb finish-args <manifest.json>

use flatpak_builder as lib;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: sigmaos-fpb <show|validate|modules|finish-args> <manifest.json>");
        return ExitCode::from(2);
    }
    let m = match lib::load(std::path::Path::new(&args[2])) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{}: {e}", args[2]);
            return ExitCode::FAILURE;
        }
    };
    match args[1].as_str() {
        "show" => {
            println!("app-id:          {}", m.app_id);
            println!("runtime:         {} {}", m.runtime, m.runtime_version);
            println!("sdk:             {}", m.sdk);
            println!("command:         {}", m.command);
            println!("modules:         {}", m.modules.len());
            println!("finish-args:     {}", m.finish_args.len());
            println!("cleanup:         {}", m.cleanup.join(", "));
            if let Some(r) = &m.rename_desktop_file {
                println!("rename-desktop:  {r}");
            }
            ExitCode::SUCCESS
        }
        "validate" => {
            let v = lib::validate(&m);
            if v.is_empty() {
                println!("{}: OK", m.app_id);
                ExitCode::SUCCESS
            } else {
                for w in &v {
                    println!("WARN {w}");
                }
                ExitCode::FAILURE
            }
        }
        "modules" => {
            for m in &m.modules {
                println!(
                    "{:<20} {:<20} {} src(s)",
                    m.name,
                    m.buildsystem,
                    m.sources.len()
                );
            }
            ExitCode::SUCCESS
        }
        "finish-args" => {
            for a in &m.finish_args {
                println!("{a}");
            }
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: sigmaos-fpb <show|validate|modules|finish-args> <manifest.json>");
            ExitCode::from(2)
        }
    }
}
