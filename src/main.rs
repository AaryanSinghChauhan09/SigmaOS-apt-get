#![forbid(unsafe_code)]
//! SigmaOS-apt-get — apt-get-compatible command line.
//!
//! Parses argv into the typed `AptInvocation` model (full apt-get command
//! set + option surface, fail-fast on unknown flags), then executes the
//! equivalent system `apt-get` invocation.

use std::process::{exit, Command};

use sigmaos_apt_get::{AptCommand, AptInvocation};

const USAGE: &str = "usage: apt-get [options] <command> [packages...]\n\
         \n\
         commands: update, upgrade, dist-upgrade, dselect-upgrade,\n\
         \x20 install, remove, purge, reinstall, source, download,\n\
         \x20 build-dep, markauto, markmanual, satisfy, autoremove,\n\
         \x20 clean, autoclean, check, dumpavail, fix-broken, help\n\
         \n\
         options: -s/--simulate, -y/--assume-yes, --assume-no,\n\
         \x20 -d/--download-only, --reinstall, --print-uris,\n\
         \x20 --only-upgrade, --no-upgrade, --allow-downgrades,\n\
         \x20 --allow-remove-essential, --allow-change-held-packages,\n\
         \x20 --allow-unauthenticated, -m/--ignore-missing,\n\
         \x20 --no-install-recommends, --no-install-suggests,\n\
         \x20 --automatic-remove, --purge, -t/--target-release,\n\
         \x20 -c/--config-file, -o/--option, --";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        help();
    }
    let inv = match AptInvocation::parse(&args) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("apt-get: {e}");
            usage();
        }
    };

    // Rebuild a canonical argv for the system apt-get.
    let mut argv: Vec<String> = vec!["apt-get".to_string()];
    argv.extend(inv.flag_argv());
    let pkgs_words = |name: &str, pkgs: &[String]| {
        std::iter::once(name.to_string())
            .chain(pkgs.iter().cloned())
            .collect::<Vec<_>>()
    };
    argv.extend(match &inv.command {
        AptCommand::Update => vec!["update".to_string()],
        AptCommand::Upgrade => vec!["upgrade".to_string()],
        AptCommand::DistUpgrade => vec!["dist-upgrade".to_string()],
        AptCommand::DselectUpgrade => vec!["dselect-upgrade".to_string()],
        AptCommand::Install(pkgs) => pkgs_words("install", pkgs),
        AptCommand::Remove(pkgs) => pkgs_words("remove", pkgs),
        AptCommand::Purge(pkgs) => pkgs_words("purge", pkgs),
        AptCommand::Reinstall(pkgs) => pkgs_words("reinstall", pkgs),
        AptCommand::Source(pkgs) => pkgs_words("source", pkgs),
        AptCommand::Download(pkgs) => pkgs_words("download", pkgs),
        AptCommand::BuildDep(pkgs) => pkgs_words("build-dep", pkgs),
        AptCommand::MarkAuto(pkgs) => pkgs_words("markauto", pkgs),
        AptCommand::MarkManual(pkgs) => pkgs_words("markmanual", pkgs),
        AptCommand::Satisfy(pkgs) => pkgs_words("satisfy", pkgs),
        AptCommand::Autoremove => vec!["autoremove".to_string()],
        AptCommand::Clean => vec!["clean".to_string()],
        AptCommand::Autoclean => vec!["autoclean".to_string()],
        AptCommand::Check => vec!["check".to_string()],
        AptCommand::Dumpavail => vec!["dumpavail".to_string()],
        AptCommand::FixBroken => vec!["fix-broken".to_string()],
        AptCommand::Help => vec!["help".to_string()],
    });

    let status = Command::new("apt-get")
        .args(&argv[1..])
        .status()
        .unwrap_or_else(|e| {
            eprintln!("apt-get: cannot execute system apt-get: {e}");
            exit(127);
        });
    exit(status.code().unwrap_or(1));
}
