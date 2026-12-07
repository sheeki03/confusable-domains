// SPDX-License-Identifier: AGPL-3.0-only

//! The command-line front end of the maintenance commands.
//!
//! Run with `cargo run -p xtask -- <command>`. The commands themselves are in
//! the library half of this crate.

use std::path::PathBuf;
use std::process::ExitCode;

use xtask::sources::{sha256_hex, verify_sources};
use xtask::{committed_dataset_dir, dataset, release, report, sources_dir, workspace_root};

const USAGE: &str = "usage: cargo run -p xtask -- <command>

commands:
  verify-sources                  check data/sources against its SHA256SUMS
  build-dataset [--out-dir <dir>] build the data file and the manifest
  check-dataset                   fail if the committed dataset is not a fresh build
  report                          write target/conformance/REPORT.md from what the suites recorded
  check-release <tag>             fail unless the tag fits and the signatures and the key are there
  release-key                     print the public key that KEYS.md marks as in use
  release-notes <tag>             print the text that opens the notes of a release";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let Some((command, rest)) = args.split_first() else {
        return Err(USAGE.to_string());
    };
    match command.as_str() {
        "verify-sources" => {
            no_arguments(command, rest)?;
            let count = verify_sources(&sources_dir())?;
            println!("verify-sources: {count} files match SHA256SUMS");
            Ok(())
        }
        "build-dataset" => {
            let dir = out_dir(rest)?.unwrap_or_else(committed_dataset_dir);
            let built = dataset::build(&sources_dir())?;
            dataset::write(&built, &dir)?;
            for (name, bytes) in built.files() {
                println!(
                    "build-dataset: wrote {} ({} bytes, sha256 {})",
                    dir.join(name).display(),
                    bytes.len(),
                    sha256_hex(bytes)
                );
            }
            println!(
                "build-dataset: {} confusable mappings, {} IDNA2008 ranges",
                built.mappings, built.ranges
            );
            Ok(())
        }
        "check-dataset" => {
            no_arguments(command, rest)?;
            let dir = committed_dataset_dir();
            let built = dataset::build(&sources_dir())?;
            dataset::check(&built, &dir)?;
            for (name, bytes) in built.files() {
                println!(
                    "check-dataset: {} is a fresh build ({} bytes, sha256 {})",
                    dir.join(name).display(),
                    bytes.len(),
                    sha256_hex(bytes)
                );
            }
            Ok(())
        }
        "report" => {
            no_arguments(command, rest)?;
            let root = workspace_root();
            let text = report::write(&root)?;
            // The report alone goes to standard output.
            print!("{text}");
            eprintln!(
                "report: wrote {}",
                root.join(report::RESULTS_DIR)
                    .join(report::REPORT_FILE)
                    .display()
            );
            Ok(())
        }
        "check-release" => {
            let [tag] = rest else {
                return Err("`check-release` takes one argument, the tag".to_string());
            };
            let found = release::check(&workspace_root(), tag)?;
            match &found.tag {
                release::Tag::Dataset(version) => {
                    println!("check-release: `{tag}` releases dataset version {version}");
                }
                release::Tag::Crate(version) => {
                    println!("check-release: `{tag}` releases version {version} of the crate");
                }
            }
            println!(
                "check-release: crate version {}, dataset version {}",
                found.crate_version, found.dataset_version
            );
            for file in &found.files {
                println!("check-release: found {file}");
            }
            println!(
                "check-release: public key in {}: {}",
                release::KEYS_FILE,
                found.public_key
            );
            Ok(())
        }
        "release-key" => {
            no_arguments(command, rest)?;
            let path = workspace_root().join(release::KEYS_FILE);
            let keys = std::fs::read_to_string(&path)
                .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            let key = release::release_key(&keys)
                .map_err(|problem| format!("{}: {problem}", release::KEYS_FILE))?;
            // The key alone, so that a script can take the output as it is.
            println!("{key}");
            Ok(())
        }
        "release-notes" => {
            let [tag] = rest else {
                return Err("`release-notes` takes one argument, the tag".to_string());
            };
            // The notes alone, so that a script can take the output as it is.
            print!("{}", release::notes(&workspace_root(), tag)?);
            Ok(())
        }
        other => Err(format!("unknown command `{other}`\n{USAGE}")),
    }
}

fn no_arguments(command: &str, rest: &[String]) -> Result<(), String> {
    match rest.first() {
        None => Ok(()),
        Some(extra) => Err(format!("`{command}` takes no argument, got `{extra}`")),
    }
}

/// Parses the arguments of `build-dataset`: nothing, `--out-dir <dir>` or
/// `--out-dir=<dir>`.
fn out_dir(rest: &[String]) -> Result<Option<PathBuf>, String> {
    match rest {
        [] => Ok(None),
        [flag, dir] if flag == "--out-dir" && !dir.is_empty() => Ok(Some(PathBuf::from(dir))),
        [flag] if flag.starts_with("--out-dir=") && flag.len() > "--out-dir=".len() => {
            Ok(Some(PathBuf::from(&flag["--out-dir=".len()..])))
        }
        _ => Err("`build-dataset` takes only `--out-dir <dir>`".to_string()),
    }
}
