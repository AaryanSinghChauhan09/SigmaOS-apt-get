#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-apt-get — apt-get command-line model, Debian-inspired.
//!
//! Two layers:
//! - [`AptCommand::parse`] — strict positional parse (command + package
//!   args), rejecting any flag. Used where flags are handled separately.
//! - [`AptInvocation::parse`] — full apt-get argv model: the complete
//!   apt-get command set plus its option surface (`-s`, `-y`, `-d`,
//!   `--reinstall`, `-o`, `-c`, `-t`, `--no-install-recommends`, ...),
//!   with options allowed before or after the command like real apt-get.
//!
//! Fail-fast throughout: unknown commands, unknown flags, missing
//! required arguments, and missing option values are all errors.

use std::fmt;

/// Errors parsing apt-get arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AptError {
    /// No command given (bare `apt-get`).
    MissingCommand,
    /// Unrecognized command, option, or flag.
    UnknownArg(String),
    /// A command that requires package/source names got none.
    MissingPackages(&'static str),
    /// A no-argument command was given positional arguments.
    UnexpectedArgs(&'static str),
    /// An option that requires a value was given none.
    MissingOptionValue(&'static str),
}

impl fmt::Display for AptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingCommand => write!(f, "no command specified"),
            Self::UnknownArg(a) => write!(f, "unknown argument: {a}"),
            Self::MissingPackages(cmd) => write!(f, "{cmd} requires package names"),
            Self::UnexpectedArgs(cmd) => write!(f, "{cmd} takes no arguments"),
            Self::MissingOptionValue(o) => write!(f, "option {o} requires a value"),
        }
    }
}

impl std::error::Error for AptError {}

/// apt-get commands that take package/source-name arguments.
const PKG_COMMANDS: &[(&str, &str)] = &[
    ("install", "install"),
    ("remove", "remove"),
    ("purge", "purge"),
    ("reinstall", "reinstall"),
    ("source", "source"),
    ("download", "download"),
    ("build-dep", "build-dep"),
    ("markauto", "markauto"),
    ("markmanual", "markmanual"),
    ("satisfy", "satisfy"),
];

/// apt-get commands that take no positional arguments.
const NULLARY_COMMANDS: &[&str] = &[
    "update",
    "upgrade",
    "dist-upgrade",
    "dselect-upgrade",
    "autoremove",
    "clean",
    "autoclean",
    "check",
    "dumpavail",
    "fix-broken",
    "help",
];

/// A parsed apt-get command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AptCommand {
    /// `apt-get autoclean` — remove obsolete downloaded packages.
    Autoclean,
    /// `apt-get autoremove` — remove orphaned dependencies.
    Autoremove,
    /// `apt-get build-dep <pkgs...>` — install build dependencies.
    BuildDep(Vec<String>),
    /// `apt-get check` — verify dependency consistency.
    Check,
    /// `apt-get clean` — clear the downloaded package cache.
    Clean,
    /// `apt-get dist-upgrade` — allow removals to satisfy deps.
    DistUpgrade,
    /// `apt-get download <pkgs...>` — download packages without installing.
    Download(Vec<String>),
    /// `apt-get dselect-upgrade` — legacy upgrade entry point.
    DselectUpgrade,
    /// `apt-get dumpavail` — dump available package records.
    Dumpavail,
    /// `apt-get fix-broken` — attempt to fix broken dependencies.
    FixBroken,
    /// `apt-get help` — show help.
    Help,
    /// `apt-get install <pkgs...>`
    Install(Vec<String>),
    /// `apt-get markauto <pkgs...>` — mark packages as automatically installed.
    MarkAuto(Vec<String>),
    /// `apt-get markmanual <pkgs...>` — mark packages as manually installed.
    MarkManual(Vec<String>),
    /// `apt-get purge <pkgs...>` — remove including config files.
    Purge(Vec<String>),
    /// `apt-get remove <pkgs...>`
    Remove(Vec<String>),
    /// `apt-get reinstall <pkgs...>` — reinstall packages.
    Reinstall(Vec<String>),
    /// `apt-get source <pkgs...>` — download source packages.
    Source(Vec<String>),
    /// `apt-get satisfy <specs...>` — install packages satisfying specs.
    Satisfy(Vec<String>),
    /// `apt-get update` — refresh package lists.
    Update,
    /// `apt-get upgrade` — upgrade installed packages conservatively.
    Upgrade,
}

impl AptCommand {
    /// Strict positional parse (command + args, no flags allowed).
    pub fn parse(args: &[String]) -> Result<Self, AptError> {
        parse_command(args)
    }

    /// Whether the command consumes positional package arguments.
    pub fn takes_packages(&self) -> bool {
        !matches!(
            self,
            Self::Autoclean
                | Self::Autoremove
                | Self::Check
                | Self::Clean
                | Self::DistUpgrade
                | Self::DselectUpgrade
                | Self::Dumpavail
                | Self::FixBroken
                | Self::Help
                | Self::Update
                | Self::Upgrade
        )
    }
}

fn parse_command(args: &[String]) -> Result<AptCommand, AptError> {
    parse_command_inner(args, false)
}

fn parse_command_inner(args: &[String], allow_dash_args: bool) -> Result<AptCommand, AptError> {
    let (cmd, rest) = args.split_first().ok_or(AptError::MissingCommand)?;
    if cmd.starts_with('-') {
        return Err(AptError::UnknownArg(cmd.clone()));
    }
    if !allow_dash_args {
        if let Some(flag) = rest.iter().find(|a| a.starts_with('-')) {
            return Err(AptError::UnknownArg(flag.clone()));
        }
    }
    let pkgs: Vec<String> = rest.to_vec();
    for (name, canon) in PKG_COMMANDS {
        if cmd == name {
            if pkgs.is_empty() {
                return Err(AptError::MissingPackages(canon));
            }
            return Ok(match *canon {
                "install" => AptCommand::Install(pkgs),
                "remove" => AptCommand::Remove(pkgs),
                "purge" => AptCommand::Purge(pkgs),
                "reinstall" => AptCommand::Reinstall(pkgs),
                "source" => AptCommand::Source(pkgs),
                "download" => AptCommand::Download(pkgs),
                "build-dep" => AptCommand::BuildDep(pkgs),
                "markauto" => AptCommand::MarkAuto(pkgs),
                "markmanual" => AptCommand::MarkManual(pkgs),
                _ => AptCommand::Satisfy(pkgs),
            });
        }
    }
    if NULLARY_COMMANDS.contains(&cmd.as_str()) {
        if !pkgs.is_empty() {
            return Err(AptError::UnexpectedArgs(match cmd.as_str() {
                "update" => "update",
                "upgrade" => "upgrade",
                "dist-upgrade" => "dist-upgrade",
                "dselect-upgrade" => "dselect-upgrade",
                "autoremove" => "autoremove",
                "clean" => "clean",
                "autoclean" => "autoclean",
                "check" => "check",
                "dumpavail" => "dumpavail",
                "fix-broken" => "fix-broken",
                _ => "help",
            }));
        }
        return Ok(match cmd.as_str() {
            "update" => AptCommand::Update,
            "upgrade" => AptCommand::Upgrade,
            "dist-upgrade" => AptCommand::DistUpgrade,
            "dselect-upgrade" => AptCommand::DselectUpgrade,
            "autoremove" => AptCommand::Autoremove,
            "clean" => AptCommand::Clean,
            "autoclean" => AptCommand::Autoclean,
            "check" => AptCommand::Check,
            "dumpavail" => AptCommand::Dumpavail,
            "fix-broken" => AptCommand::FixBroken,
            _ => AptCommand::Help,
        });
    }
    Err(AptError::UnknownArg(cmd.clone()))
}

/// apt-get options (`-s`, `-y`, `-d`, `-o`, `-c`, `-t`, ...).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AptOptions {
    /// `-y`/`--assume-yes`/`--yes` — answer yes to prompts.
    pub assume_yes: bool,
    /// `--assume-no` — answer no to prompts.
    pub assume_no: bool,
    /// `-s`/`--simulate` — show what would happen, change nothing.
    pub simulate: bool,
    /// `-d`/`--download-only` — download packages without installing.
    pub download_only: bool,
    /// `--reinstall` — reinstall already-installed packages.
    pub reinstall: bool,
    /// `--print-uris` — print URIs instead of downloading.
    pub print_uris: bool,
    /// `--only-upgrade` — do not install new packages.
    pub only_upgrade: bool,
    /// `--no-upgrade` — do not upgrade installed packages.
    pub no_upgrade: bool,
    /// `--allow-downgrades` — permit version downgrades.
    pub allow_downgrades: bool,
    /// `--allow-remove-essential` — permit removing Essential packages.
    pub allow_remove_essential: bool,
    /// `--allow-change-held-packages` — permit changing held packages.
    pub allow_change_held_packages: bool,
    /// `--allow-unauthenticated` — permit unauthenticated packages.
    pub allow_unauthenticated: bool,
    /// `-m`/`--ignore-missing` — ignore unresolvable packages.
    pub ignore_missing: bool,
    /// `--no-install-recommends` — skip Recommends.
    pub no_install_recommends: bool,
    /// `--no-install-suggests` — skip Suggests.
    pub no_install_suggests: bool,
    /// `--automatic-remove` — remove unused deps after operation.
    pub automatic_remove: bool,
    /// `--purge` — purge config files on autoremove/remove.
    pub purge: bool,
    /// `-t`/`--target-release`/`--default-release` — target release/suite.
    pub target_release: Option<String>,
    /// `-c`/`--config-file` — extra apt config files.
    pub config_files: Vec<String>,
    /// `-o`/`--option` — `key=value` configuration overrides.
    pub options: Vec<String>,
}

/// A full apt-get invocation: command plus options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AptInvocation {
    /// The parsed command.
    pub command: AptCommand,
    /// Parsed options.
    pub options: AptOptions,
}

impl AptInvocation {
    /// Parse a complete apt-get argv (flags may appear anywhere, like
    /// real apt-get). `--` ends option processing.
    pub fn parse(args: &[String]) -> Result<Self, AptError> {
        let mut opts = AptOptions::default();
        let mut positional: Vec<String> = Vec::new();
        let mut i = 0usize;
        let mut opts_done = false;
        let mut saw_ddash = false;
        while i < args.len() {
            let a = &args[i];
            if !opts_done && a == "--" {
                opts_done = true;
                saw_ddash = true;
                i += 1;
                continue;
            }
            if !opts_done && a.starts_with('-') && a != "-" {
                i = parse_flag(a, args, i, &mut opts)?;
                continue;
            }
            positional.push(a.clone());
            i += 1;
        }
        // First positional is the command; the rest its arguments.
        // `--` permits dash-leading package names (e.g. `-foo`).
        if positional.is_empty() {
            return Err(AptError::MissingCommand);
        }
        let cmd = parse_command_inner(&positional, saw_ddash)?;
        Ok(Self {
            command: cmd,
            options: opts,
        })
    }

    /// Serialize options back to canonical apt-get flags (for passing
    /// through to the real binary).
    pub fn flag_argv(&self) -> Vec<String> {
        let o = &self.options;
        let mut v = Vec::new();
        if o.assume_yes {
            v.push("--assume-yes".into());
        }
        if o.assume_no {
            v.push("--assume-no".into());
        }
        if o.simulate {
            v.push("--simulate".into());
        }
        if o.download_only {
            v.push("--download-only".into());
        }
        if o.reinstall {
            v.push("--reinstall".into());
        }
        if o.print_uris {
            v.push("--print-uris".into());
        }
        if o.only_upgrade {
            v.push("--only-upgrade".into());
        }
        if o.no_upgrade {
            v.push("--no-upgrade".into());
        }
        if o.allow_downgrades {
            v.push("--allow-downgrades".into());
        }
        if o.allow_remove_essential {
            v.push("--allow-remove-essential".into());
        }
        if o.allow_change_held_packages {
            v.push("--allow-change-held-packages".into());
        }
        if o.allow_unauthenticated {
            v.push("--allow-unauthenticated".into());
        }
        if o.ignore_missing {
            v.push("--ignore-missing".into());
        }
        if o.no_install_recommends {
            v.push("--no-install-recommends".into());
        }
        if o.no_install_suggests {
            v.push("--no-install-suggests".into());
        }
        if o.automatic_remove {
            v.push("--automatic-remove".into());
        }
        if o.purge {
            v.push("--purge".into());
        }
        if let Some(t) = &o.target_release {
            v.push(format!("--target-release={t}"));
        }
        for c in &o.config_files {
            v.push(format!("--config-file={c}"));
        }
        for op in &o.options {
            v.push(format!("--option={op}"));
        }
        v
    }
}

/// Parse one flag token at args[i]; returns the next index to process.
fn parse_flag(
    a: &str,
    args: &[String],
    i: usize,
    opts: &mut AptOptions,
) -> Result<usize, AptError> {
    // Normalize the flag token: `--opt=value` splits at '='; short
    // value-options accept attached values (`-tstable`, `-oFoo=bar`).
    let (flag, attached): (&str, Option<String>) = if a.starts_with("--") {
        match a.find('=') {
            Some(p) => (&a[..p], Some(a[p + 1..].to_string())),
            None => (a, None),
        }
    } else if a.len() > 2 && matches!(&a[..2], "-t" | "-c" | "-o") {
        // Attached short-option value: -tstable, -oFoo=bar, -cFILE.
        (&a[..2], Some(a[2..].to_string()))
    } else {
        (a, None)
    };
    let inline_val = attached;
    // Resolve an option value: inline `=v`, attached `-oValue`, or the
    // next argv element. Returns (value, next_index).
    let value = |name: &'static str| -> Result<(String, usize), AptError> {
        if let Some(v) = &inline_val {
            return Ok((v.clone(), i + 1));
        }
        let j = i + 1;
        if j >= args.len() {
            return Err(AptError::MissingOptionValue(name));
        }
        Ok((args[j].clone(), j + 1))
    };
    match flag {
        "-y" | "--yes" | "--assume-yes" => {
            opts.assume_yes = true;
            Ok(i + 1)
        }
        "--assume-no" => {
            opts.assume_no = true;
            Ok(i + 1)
        }
        "-s" | "--simulate" => {
            opts.simulate = true;
            Ok(i + 1)
        }
        "-d" | "--download-only" => {
            opts.download_only = true;
            Ok(i + 1)
        }
        "--reinstall" => {
            opts.reinstall = true;
            Ok(i + 1)
        }
        "--print-uris" => {
            opts.print_uris = true;
            Ok(i + 1)
        }
        "--only-upgrade" => {
            opts.only_upgrade = true;
            Ok(i + 1)
        }
        "--no-upgrade" => {
            opts.no_upgrade = true;
            Ok(i + 1)
        }
        "--allow-downgrades" => {
            opts.allow_downgrades = true;
            Ok(i + 1)
        }
        "--allow-remove-essential" => {
            opts.allow_remove_essential = true;
            Ok(i + 1)
        }
        "--allow-change-held-packages" => {
            opts.allow_change_held_packages = true;
            Ok(i + 1)
        }
        "--allow-unauthenticated" => {
            opts.allow_unauthenticated = true;
            Ok(i + 1)
        }
        "-m" | "--ignore-missing" => {
            opts.ignore_missing = true;
            Ok(i + 1)
        }
        "--no-install-recommends" => {
            opts.no_install_recommends = true;
            Ok(i + 1)
        }
        "--no-install-suggests" => {
            opts.no_install_suggests = true;
            Ok(i + 1)
        }
        "--automatic-remove" => {
            opts.automatic_remove = true;
            Ok(i + 1)
        }
        "--purge" => {
            opts.purge = true;
            Ok(i + 1)
        }
        "-t" | "--target-release" | "--default-release" => {
            let (v, next) = value("--target-release")?;
            opts.target_release = Some(v);
            Ok(next)
        }
        "-c" | "--config-file" => {
            let (v, next) = value("--config-file")?;
            opts.config_files.push(v);
            Ok(next)
        }
        "-o" | "--option" => {
            let (v, next) = value("--option")?;
            opts.options.push(v);
            Ok(next)
        }
        _ => Err(AptError::UnknownArg(a.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parse_install() {
        assert_eq!(
            AptCommand::parse(&args(&["install", "bash", "vim"])),
            Ok(AptCommand::Install(vec!["bash".into(), "vim".into()]))
        );
    }

    #[test]
    fn parse_update_and_dist_upgrade() {
        assert_eq!(
            AptCommand::parse(&args(&["update"])),
            Ok(AptCommand::Update)
        );
        assert_eq!(
            AptCommand::parse(&args(&["dist-upgrade"])),
            Ok(AptCommand::DistUpgrade)
        );
    }

    #[test]
    fn missing_command_fails() {
        assert_eq!(AptCommand::parse(&[]), Err(AptError::MissingCommand));
    }

    #[test]
    fn install_without_packages_fails() {
        assert_eq!(
            AptCommand::parse(&args(&["install"])),
            Err(AptError::MissingPackages("install"))
        );
    }

    #[test]
    fn unknown_command_fails() {
        assert!(matches!(
            AptCommand::parse(&args(&["frobnicate"])),
            Err(AptError::UnknownArg(_))
        ));
    }

    #[test]
    fn leading_flag_rejected() {
        assert!(matches!(
            AptCommand::parse(&args(&["-y", "install", "x"])),
            Err(AptError::UnknownArg(_))
        ));
    }

    #[test]
    fn nullary_command_rejects_args() {
        assert_eq!(
            AptCommand::parse(&args(&["update", "extra"])),
            Err(AptError::UnexpectedArgs("update"))
        );
    }

    #[test]
    fn invocation_flags_before_command() {
        let inv = AptInvocation::parse(&args(&["-y", "--simulate", "install", "bash"])).unwrap();
        assert_eq!(inv.command, AptCommand::Install(vec!["bash".into()]));
        assert!(inv.options.assume_yes);
        assert!(inv.options.simulate);
    }

    #[test]
    fn invocation_flags_after_command() {
        let inv = AptInvocation::parse(&args(&["install", "-d", "--reinstall", "vim"])).unwrap();
        assert_eq!(inv.command, AptCommand::Install(vec!["vim".into()]));
        assert!(inv.options.download_only);
        assert!(inv.options.reinstall);
    }

    #[test]
    fn invocation_long_opt_value() {
        let inv = AptInvocation::parse(&args(&[
            "-t",
            "stable",
            "-o",
            "Debug::pkgProblemResolver=true",
            "install",
            "x",
        ]))
        .unwrap();
        assert_eq!(inv.options.target_release.as_deref(), Some("stable"));
        assert_eq!(
            inv.options.options,
            vec!["Debug::pkgProblemResolver=true".to_string()]
        );
    }

    #[test]
    fn invocation_inline_value() {
        let inv = AptInvocation::parse(&args(&["--target-release=testing", "upgrade"])).unwrap();
        assert_eq!(inv.options.target_release.as_deref(), Some("testing"));
    }

    #[test]
    fn missing_option_value_fails() {
        assert_eq!(
            AptInvocation::parse(&args(&["-t"])),
            Err(AptError::MissingOptionValue("--target-release"))
        );
    }

    #[test]
    fn unknown_flag_fails() {
        assert!(matches!(
            AptInvocation::parse(&args(&["--frobnicate", "update"])),
            Err(AptError::UnknownArg(_))
        ));
    }

    #[test]
    fn double_dash_ends_options() {
        let inv = AptInvocation::parse(&args(&["install", "--", "-weird-pkg"])).unwrap();
        assert_eq!(inv.command, AptCommand::Install(vec!["-weird-pkg".into()]));
    }

    #[test]
    fn flag_argv_roundtrip() {
        let inv = AptInvocation::parse(&args(&[
            "-y",
            "-s",
            "--no-install-recommends",
            "dist-upgrade",
        ]))
        .unwrap();
        let f = inv.flag_argv();
        assert!(f.contains(&"--assume-yes".to_string()));
        assert!(f.contains(&"--simulate".to_string()));
        assert!(f.contains(&"--no-install-recommends".to_string()));
    }

    #[test]
    fn full_command_set() {
        for c in [
            "autoclean",
            "autoremove",
            "check",
            "clean",
            "dist-upgrade",
            "dselect-upgrade",
            "dumpavail",
            "fix-broken",
            "help",
            "update",
            "upgrade",
        ] {
            assert!(AptCommand::parse(&args(&[c])).is_ok(), "{c}");
        }
        assert_eq!(
            AptCommand::parse(&args(&["reinstall", "bash"])),
            Ok(AptCommand::Reinstall(vec!["bash".into()]))
        );
        assert_eq!(
            AptCommand::parse(&args(&["markauto", "libfoo1"])),
            Ok(AptCommand::MarkAuto(vec!["libfoo1".into()]))
        );
    }
}
