// SPDX-License-Identifier: AGPL-3.0-only

//! Security and consistency invariants for the GitHub Actions workflows.
//!
//! Keeps only high-signal invariants that do not break on routine prose or
//! workflow additions: SHA-pinned actions, least-privilege permissions,
//! credential-free checkouts, suite matrix parity, `docs/verify.md` command
//! parity, a cargo-deny step for every lock file, fuzz script permissions,
//! and lockfile version sync with `fuzz/`.

use std::fs;
use std::path::PathBuf;

use crate::dataset;
use crate::report::SUITES;

fn root() -> PathBuf {
    crate::workspace_root()
}

fn read(rel: &str) -> String {
    let path = root().join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// Every workflow file under `.github/workflows`, sorted by file name.
fn workflows() -> Vec<(String, String)> {
    let dir = root().join(".github/workflows");
    let mut names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".yml") || name.ends_with(".yaml"))
        .collect();
    names.sort();
    assert!(!names.is_empty(), "no workflow files found");
    names
        .into_iter()
        .map(|name| {
            let text = read(&format!(".github/workflows/{name}"));
            (name, text)
        })
        .collect()
}

/// The lines of the `sh` code blocks in the section of `document` that
/// starts with the heading `heading`, one list of lines per block.
fn shell_blocks(document: &str, heading: &str) -> Vec<Vec<String>> {
    let mut blocks = Vec::new();
    let mut in_section = false;
    let mut block: Option<Vec<String>> = None;
    for line in document.lines() {
        if line.starts_with("## ") {
            in_section = line == heading;
            continue;
        }
        if !in_section {
            continue;
        }
        match &mut block {
            None if line == "```sh" => block = Some(Vec::new()),
            None => {}
            Some(_) if line == "```" => blocks.extend(block.take()),
            Some(lines) => lines.push(line.to_string()),
        }
    }
    assert!(block.is_none(), "a code block of {heading} is not closed");
    blocks
}

#[test]
fn every_workflow_action_is_pinned_to_a_commit_sha() {
    for (name, text) in workflows() {
        let mut uses_count = 0;
        for (index, line) in text.lines().enumerate() {
            let trimmed = line.trim_start().trim_start_matches("- ");
            let Some(rest) = trimmed.strip_prefix("uses: ") else {
                continue;
            };
            uses_count += 1;
            let spec = rest.split_whitespace().next().unwrap_or("");
            let Some((_action, rev)) = spec.split_once('@') else {
                panic!("{name}:{}: `{spec}` has no `@<sha>` pin", index + 1);
            };
            let is_sha = rev.len() == 40
                && rev
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
            assert!(
                is_sha,
                "{name}:{}: `{spec}` is not pinned to a 40-hex commit SHA",
                index + 1
            );
        }
        assert!(uses_count > 0, "{name} has no action steps");
    }
}

#[test]
fn every_workflow_has_least_privilege_permissions() {
    let mut writers = Vec::new();
    for (name, text) in workflows() {
        assert_eq!(
            text.matches("\npermissions:\n  contents: read\n").count(),
            1,
            "{name}: missing top-level `permissions: contents: read`"
        );
        assert!(!text.contains("write-all"), "{name}");
        assert!(!text.contains("pull_request_target"), "{name}");

        let lines: Vec<&str> = text.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            if line.trim() != "permissions:" {
                continue;
            }
            let permission = lines.get(index + 1).map(|line| line.trim());
            assert!(
                matches!(permission, Some("contents: read" | "contents: write")),
                "{name}: unexpected permission at line {}",
                index + 2
            );
            // Reject any second permission line nested under this `permissions:` block.
            let indent = |line: &str| line.len() - line.trim_start().len();
            assert!(
                lines
                    .get(index + 2)
                    .is_none_or(|next| next.is_empty() || indent(next) <= indent(line)),
                "{name}: more than one permission at line {}",
                index + 1
            );
            if permission == Some("contents: write") {
                let job = lines[..index]
                    .iter()
                    .rev()
                    .find(|line| line.starts_with("  ") && !line.starts_with("   "))
                    .map(|line| line.trim().to_string());
                writers.push((name.clone(), job));
            }
        }
    }
    assert_eq!(
        writers,
        [("release.yml".to_string(), Some("release:".to_string()))],
        "only the release job may request contents: write"
    );
}

#[test]
fn every_checkout_disables_persisted_credentials() {
    for (name, text) in workflows() {
        let lines: Vec<&str> = text.lines().collect();
        let mut checkouts = 0;
        for (index, line) in lines.iter().enumerate() {
            if !line.contains("uses: actions/checkout@") {
                continue;
            }
            checkouts += 1;
            assert_eq!(
                lines.get(index + 1).map(|line| line.trim()),
                Some("with:"),
                "{name}: line {}",
                index + 1
            );
            assert_eq!(
                lines.get(index + 2).map(|line| line.trim()),
                Some("persist-credentials: false"),
                "{name}: line {}",
                index + 1
            );
        }
        assert!(checkouts > 0, "{name}");
    }
}

#[test]
fn conformance_matrix_matches_suites() {
    let expected: Vec<(String, String)> = SUITES
        .iter()
        .map(|suite| (suite.name.to_string(), suite.title.to_string()))
        .collect();
    for name in ["ci.yml", "release.yml"] {
        let text = read(&format!(".github/workflows/{name}"));
        let lines: Vec<&str> = text.lines().collect();
        let mut entries = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            let Some(suite) = line.trim().strip_prefix("- suite: ") else {
                continue;
            };
            let title = lines
                .get(index + 1)
                .and_then(|next| next.trim().strip_prefix("title: \""))
                .and_then(|rest| rest.strip_suffix('"'))
                .unwrap_or_else(|| panic!("{name}: `{suite}` has no quoted title"));
            entries.push((suite.to_string(), title.to_string()));
        }
        assert_eq!(entries, expected, "{name}");
    }
}

#[test]
fn release_workflow_runs_verify_md_commands() {
    let document = read("docs/verify.md");
    let workflow = read(".github/workflows/release.yml");
    let blocks = shell_blocks(&document, "## 3. With the minisign command-line tool");
    assert_eq!(blocks.len(), 4, "{blocks:?}");

    let data = dataset::data_file_name();
    let manifest = dataset::manifest_file_name();
    let commands: Vec<String> = blocks.iter().map(|block| block.join("\n")).collect();
    assert!(commands[0].contains(&format!("-x {data}.minisig")));
    assert!(commands[0].ends_with(&format!("-m {data}")));
    assert!(commands[1].contains(&format!("-x {manifest}.minisig")));
    assert!(commands[1].ends_with(&format!("-m {manifest}")));
    assert_eq!(commands[2], format!("shasum -a 256 {data}"));
    assert_eq!(commands[3], format!("head -n 4 {data}"));

    let lines: Vec<&str> = workflow.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.trim() == "- name: Run the commands of docs/verify.md")
        .expect("release.yml has the verify.md step");
    let script_start = start
        + 1
        + lines[start + 1..]
            .iter()
            .position(|line| line.trim() == "run: |")
            .expect("the step has a script");
    let indent = "          ";
    let script: Vec<&str> = lines[script_start + 1..]
        .iter()
        .take_while(|line| line.is_empty() || line.starts_with(indent))
        .map(|line| line.strip_prefix(indent).unwrap_or(""))
        .collect();
    let script: Vec<&str> = script
        .into_iter()
        .rev()
        .skip_while(|line| line.is_empty())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    let mut expected: Vec<&str> = Vec::new();
    for block in &blocks {
        if !expected.is_empty() {
            expected.push("");
        }
        expected.extend(block.iter().map(String::as_str));
    }
    assert_eq!(script, expected);
    // The release job must wait for the workspace test job as well.
    assert!(workflow.contains("run: cargo test --workspace --locked\n"));
    assert!(workflow.contains("needs: [test, dataset, signatures, conformance-report]\n"));
}

#[test]
fn every_lock_file_has_a_cargo_deny_step() {
    // `cargo deny check` at the root reads the lock file of the workspace
    // only. A crate outside the workspace has a lock file of its own, so it
    // needs a step and a configuration of its own, or nothing checks the
    // licences and advisories of what it locks.
    let ci = read(".github/workflows/ci.yml");
    let locks: Vec<String> = crate::repository::repository_files()
        .into_iter()
        .filter(|path| path == "Cargo.lock" || path.ends_with("/Cargo.lock"))
        .collect();
    assert!(locks.iter().any(|path| path == "Cargo.lock"), "{locks:?}");
    for lock in &locks {
        let step = match lock.strip_suffix("/Cargo.lock") {
            None => "run: cargo deny check\n".to_string(),
            Some(dir) => {
                assert!(
                    root().join(dir).join("deny.toml").is_file(),
                    "{dir}/deny.toml is missing"
                );
                format!(
                    "run: cargo deny --manifest-path {dir}/Cargo.toml --config {dir}/deny.toml \
                     check\n"
                )
            }
        };
        assert!(
            ci.contains(&step),
            "ci.yml has no step `{}` for {lock}",
            step.trim()
        );
    }
}

#[cfg(unix)]
#[test]
fn fuzz_script_is_executable() {
    use std::os::unix::fs::PermissionsExt;
    let mode = fs::metadata(root().join("fuzz/fuzz.sh"))
        .unwrap()
        .permissions()
        .mode();
    assert_ne!(mode & 0o100, 0, "fuzz/fuzz.sh has mode {mode:o}");
    assert!(read("fuzz/fuzz.sh").starts_with("#!/usr/bin/env bash\n"));
}

fn locked_packages(lock: &str) -> Vec<(String, Vec<String>)> {
    let mut packages: Vec<(String, Vec<String>)> = Vec::new();
    for block in lock.split("[[package]]\n").skip(1) {
        let field = |name: &str| {
            block
                .lines()
                .find_map(|line| line.strip_prefix(name))
                .and_then(|rest| rest.strip_prefix(" = \""))
                .and_then(|rest| rest.strip_suffix('"'))
                .unwrap_or_else(|| panic!("a package without `{name}`:\n{block}"))
                .to_string()
        };
        let (name, version) = (field("name"), field("version"));
        match packages.iter_mut().find(|(seen, _)| *seen == name) {
            Some((_, versions)) => versions.push(version),
            None => packages.push((name, vec![version])),
        }
    }
    packages
}

#[test]
fn fuzz_lockfile_matches_workspace_versions() {
    let workspace = locked_packages(&read("Cargo.lock"));
    let fuzz = locked_packages(&read("fuzz/Cargo.lock"));
    let mut shared = 0;
    for (name, versions) in &fuzz {
        let Some((_, in_workspace)) = workspace.iter().find(|(seen, _)| seen == name) else {
            continue;
        };
        assert_eq!(
            versions, in_workspace,
            "{name}: fuzz/Cargo.lock (left) and Cargo.lock (right) differ"
        );
        shared += 1;
    }
    assert!(shared >= 30, "{shared} shared packages");
}
