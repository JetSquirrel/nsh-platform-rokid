//! `nsh-platform-rokid`: the `rokid` target of the nsh command line.
//! `nsh package --target rokid` (and `run`, `dev`, `test`) finds this
//! program on `PATH` and runs it with the command and its arguments, `NSH`
//! set to the nsh executable (NSH's external target protocol, its
//! `docs/dev/platforms.md`).
//!
//! `package` turns an NSH app into a Rokid AIUI agent project:
//!
//! 1. `$NSH build <app>` describes the app's Rust crates and writes NSH's
//!    generated workspace, whose crate `rust-app` (`nsh_rust_app`) has the
//!    app's UI sets and root;
//! 2. a runner crate in `.nsh/rokid/runner` links it with this platform's
//!    backend ([`runner`]) and is built for `wasm32-unknown-unknown`;
//! 3. the module's imports are checked against what the runtime provides
//!    ([`wasm::imports`]);
//! 4. the runtime (`runtime/`, embedded here), the page's generated
//!    template and the module are written out as an AIUI project
//!    ([`project`]), which the Rokid AIX CLI (`aix`) checks, previews, packs
//!    and installs.
//!
//! Derived from nsh-platform-miniprogram (Apache-2.0).

mod project;
mod runner;
mod wasm;

use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

use anyhow::{Context as _, bail};

const USAGE: &str = "\
nsh-platform-rokid: run Native Shell apps on Rokid Glasses (AIUI)

Usage (through nsh, which finds this program on PATH):
  nsh package [APP] --target rokid [--out DIR] [--aix]
  nsh run [APP] --target rokid [--device]

Commands:
  package   Build the app into an AIUI project (default: .nsh/out/rokid);
            --aix also packs it into an .aix file next to it
  run, dev  Build it into .nsh/rokid/project and preview it (`aix preview`);
            --device installs it on the glasses and opens it instead
  test      Not on this platform: `nsh test` runs the app's tests headless

Options:
  -o, --out DIR    Where `package` writes the project
      --aix        `package`: also pack an .aix (`aix pack`)
      --device     `run`: install on Rokid Glasses over ADB (`aix install`)
      --depth N    How deep the page draws views (default: 24)
  -v, --verbose    Show cargo's output
  -h, --help       Show this help
  -V, --version    Show the version

Needs the Rokid AIX CLI: npm install -g @yodaos-pkg/aix-cli";

/// What a command was asked to do.
#[derive(Debug, Default, PartialEq)]
struct Options {
    command: String,
    app: Option<PathBuf>,
    out: Option<PathBuf>,
    aix: bool,
    device: bool,
    depth: Option<usize>,
    verbose: bool,
}

fn parse(args: impl IntoIterator<Item = OsString>) -> anyhow::Result<Options> {
    let mut options = Options::default();
    let mut args = args.into_iter().map(|a| a.to_string_lossy().into_owned());
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().with_context(|| format!("{name} needs a value"));
        match arg.as_str() {
            "-h" | "--help" => options.command = "help".into(),
            "-V" | "--version" => options.command = "version".into(),
            "-v" | "--verbose" => options.verbose = true,
            "-o" | "--out" => options.out = Some(value(&arg)?.into()),
            "--aix" => options.aix = true,
            "--device" => options.device = true,
            "--depth" => {
                let n = value(&arg)?;
                options.depth = Some(n.parse().with_context(|| format!("--depth {n}: not a number"))?)
            }
            // `nsh package`'s release flag: packages are release builds here.
            "--release" => {}
            flag if flag.starts_with('-') => {
                bail!("{flag} is not an option of the rokid target\n\n{USAGE}")
            }
            _ if options.command.is_empty() => options.command = arg,
            _ if options.app.is_none() => options.app = Some(arg.into()),
            _ => bail!("unexpected argument {arg}\n\n{USAGE}"),
        }
    }
    Ok(options)
}

fn main() -> ExitCode {
    match run(parse(env::args_os().skip(1))) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(options: anyhow::Result<Options>) -> anyhow::Result<()> {
    let options = options?;
    match options.command.as_str() {
        "" | "help" => println!("{USAGE}"),
        "version" => println!("nsh-platform-rokid {}", env!("CARGO_PKG_VERSION")),
        "package" => {
            let app = app_dir(&options)?;
            let out = match &options.out {
                Some(out) => out.clone(),
                None => app.join(".nsh/out/rokid"),
            };
            package(&app, &out, &options)?;
            println!("✓ wrote the AIUI project to {}", out.display());
            if options.aix {
                let file = out.with_extension("aix");
                aix(&[OsString::from("pack"), out.clone().into(), "-o".into(), file.clone().into()])?;
                println!("✓ packed {}", file.display());
            } else {
                println!("  preview it with `aix preview {}`", out.display());
            }
        }
        "run" | "dev" => {
            let app = app_dir(&options)?;
            let out = app.join(".nsh/rokid/project");
            package(&app, &out, &options)?;
            if options.device {
                aix(&["install".into(), out.clone().into()])?;
                aix(&["launch-page".into(), out.into(), "pages/index/index".into()])?;
            } else {
                aix(&["preview".into(), out.into(), "--launch".into()])?;
            }
        }
        "test" => bail!(
            "the rokid target runs no tests itself: `nsh test` runs the app's tests \
             headless, on NSH's engine, as this platform runs it"
        ),
        other => bail!("{other} is not a command of the rokid target\n\n{USAGE}"),
    }
    Ok(())
}

/// The app's directory: `APP` (a directory or its entry file) or the
/// current one, with its `nsh.json`.
fn app_dir(options: &Options) -> anyhow::Result<PathBuf> {
    let given = options.app.clone().unwrap_or_else(|| ".".into());
    let dir = match given.is_file() {
        true => given.parent().map(Path::to_path_buf).unwrap_or_default(),
        false => given,
    };
    let dir = if dir.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        dir
    };
    if !dir.join("nsh.json").is_file() {
        bail!(
            "{} has no nsh.json: give the app's directory",
            dir.display()
        );
    }
    dir.canonicalize()
        .with_context(|| format!("no {}", dir.display()))
}

/// The nsh executable that ran this one (`NSH`), or the one on `PATH`.
fn nsh() -> OsString {
    env::var_os("NSH").unwrap_or_else(|| "nsh".into())
}

fn package(app: &Path, out: &Path, options: &Options) -> anyhow::Result<()> {
    let config = project::AppConfig::read(app)?;
    // NSH writes its generated workspace, with the app's root (`rust-app`).
    let status = Command::new(nsh())
        .arg("build")
        .arg(app)
        .arg("--out")
        .arg(app.join(".nsh/rokid/build"))
        .status()
        .context("running nsh (set NSH or put nsh on PATH)")?;
    if !status.success() {
        bail!("nsh build failed");
    }
    // Where NSH writes its generated crate: `.nsh/rust-describe` from nsh
    // 0.10, `.nsh/rust` before.
    let rust_app = [".nsh/rust-describe/rust-app", ".nsh/rust/rust-app"]
        .into_iter()
        .map(|dir| app.join(dir))
        .find(|dir| dir.join("Cargo.toml").is_file())
        .unwrap_or_else(|| app.join(".nsh/rust-describe/rust-app"));
    if !rust_app.join("Cargo.toml").is_file() {
        bail!(
            "{} is not a Rust app: this platform runs apps whose root is a Rust component \
             (nsh.json \"rust\" and \"root\") so far; see the README's \"Status\"",
            app.display()
        );
    }
    let runner = app.join(".nsh/rokid/runner");
    runner::write(&runner, &rust_app)?;
    let module = runner::build(&runner, options.verbose)?;
    wasm::check(&wasm::imports(&std::fs::read(&module)?)?)?;
    let assets = app.join(".nsh/rokid/build/assets");
    project::write(
        out,
        &config,
        &module,
        assets.is_dir().then_some(assets.as_path()),
        options.depth.unwrap_or(project::DEFAULT_DEPTH),
    )?;
    // `aix check`: the project as AIUI reads it, when the CLI is there.
    if which("aix").is_some() {
        aix(&["check".into(), out.into()])?;
    }
    Ok(())
}

/// The Rokid AIX CLI on `PATH`.
fn which(name: &str) -> Option<PathBuf> {
    env::var_os("PATH")
        .into_iter()
        .flat_map(|paths| env::split_paths(&paths).collect::<Vec<_>>())
        .map(|dir| dir.join(name))
        .find(|p| p.is_file())
}

/// Runs `aix` with `args`.
fn aix(args: &[OsString]) -> anyhow::Result<()> {
    let cli = which("aix").context(
        "the Rokid AIX CLI is not on PATH: npm install -g @yodaos-pkg/aix-cli",
    )?;
    let status = Command::new(&cli)
        .args(args)
        .status()
        .with_context(|| format!("running {}", cli.display()))?;
    if !status.success() {
        bail!("aix {} failed", args.first().map(|a| a.to_string_lossy()).unwrap_or_default());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<OsString> {
        line.split_whitespace().map(OsString::from).collect()
    }

    #[test]
    fn nsh_s_arguments() {
        let options = parse(args("-v package examples/counter --out dist --aix --depth 8")).unwrap();
        assert_eq!(
            options,
            Options {
                command: "package".into(),
                app: Some("examples/counter".into()),
                out: Some("dist".into()),
                aix: true,
                device: false,
                depth: Some(8),
                verbose: true,
            }
        );
        assert!(parse(args("package --sign")).is_err());
        assert_eq!(parse(args("run")).unwrap().command, "run");
    }
}
