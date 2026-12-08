#![forbid(unsafe_code)]
//! SigmaOS-apt-get — apt-get-compatible command line.
//!
//! Parses argv into the typed `AptCommand` model (fail-fast on unknown
//! commands/flags), then executes the equivalent system `apt-get`
//! invocation, passing through `-y`/`--assume-yes` and `-s`/`--simulate`.

use std::process::{exit, Command};

use sigmaos_apt_get::AptCommand;

/// Global flags understood ahead of the command model.
#[derive(Default)]
struct Flags {
    assume_yes: bool,
    simulate: bool,
}

fn usage() -> ! {
    eprintln!(
        "usage: apt-get [flags] <command> [packages...]\n\
         \n\
         commands: update, upgrade, dist-upgrade, install, remove,\n\
         \x20 purge, autoremove, clean\n\
         \n\
         flags: -y/--assume-yes, -s/--simulate, --"
    );
    exit(2);
}

/// Split argv into recognized global flags and the remaining positional
/// arguments for `AptCommand::parse`.
fn split_flags(args: &[String]) -> Result<(Flags, Vec<String>), String> {
    let mut flags = Flags::default();
    let mut rest = Vec::new();
    let mut positional_only = false;
    for arg in args {
        if positional_only {
            rest.push(arg.clone());
            continue;
        }
        match arg.as_str() {
            "--" => positional_only = true,
            "-y" | "--yes" | "--assume-yes" => flags.assume_yes = true,
            "-s" | "--simulate" | "--dry-run" => flags.simulate = true,
            _ if arg.starts_with('-') => {
                return Err(format!("unsupported option: {arg}"));
            }
            _ => rest.push(arg.clone()),
        }
    }
    Ok((flags, rest))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        usage();
    }
    let (flags, positional) = match split_flags(&args) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("apt-get: {e}");
            exit(2);
        }
    };
    let cmd = match AptCommand::parse(&positional) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("apt-get: {e}");
            usage();
        }
    };

    // Rebuild a canonical argv for the system apt-get.
    let mut argv: Vec<String> = vec!["apt-get".to_string()];
    if flags.assume_yes {
        argv.push("--assume-yes".to_string());
    }
    if flags.simulate {
        argv.push("--simulate".to_string());
    }
    let words = match &cmd {
        AptCommand::Update => vec!["update".to_string()],
        AptCommand::Upgrade => vec!["upgrade".to_string()],
        AptCommand::DistUpgrade => vec!["dist-upgrade".to_string()],
        AptCommand::Install(pkgs) => std::iter::once("install".to_string())
            .chain(pkgs.iter().cloned())
            .collect(),
        AptCommand::Remove(pkgs) => std::iter::once("remove".to_string())
            .chain(pkgs.iter().cloned())
            .collect(),
        AptCommand::Purge(pkgs) => std::iter::once("purge".to_string())
            .chain(pkgs.iter().cloned())
            .collect(),
        AptCommand::Autoremove => vec!["autoremove".to_string()],
        AptCommand::Clean => vec!["clean".to_string()],
    };
    argv.extend(words);

    let status = Command::new("apt-get")
        .args(&argv[1..])
        .status()
        .unwrap_or_else(|e| {
            eprintln!("apt-get: cannot execute system apt-get: {e}");
            exit(127);
        });
    exit(status.code().unwrap_or(1));
}
