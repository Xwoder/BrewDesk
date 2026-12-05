use crate::model::{
    parse_outdated, OutdatedEntry, Package, PackageKey, PackageKind, PackageSnapshot,
};
use std::process::Command;

pub fn packages(kind: PackageKind) -> Vec<Package> {
    match Command::new("brew")
        .args(["list", kind.brew_flag(), "--versions"])
        .output()
    {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| {
                let mut parts = line.split_whitespace();
                let name = parts.next()?;
                Some(Package {
                    name: name.to_string(),
                    version: parts.collect::<Vec<_>>().join(", "),
                    kind,
                })
            })
            .collect(),
        Ok(output) => {
            eprintln!(
                "brew list {} failed: {}",
                kind.brew_flag(),
                String::from_utf8_lossy(&output.stderr).trim()
            );
            Vec::new()
        }
        Err(error) => {
            eprintln!("failed to run brew: {error}");
            Vec::new()
        }
    }
}

pub fn outdated() -> (Vec<OutdatedEntry>, Vec<OutdatedEntry>) {
    match Command::new("brew").args(["outdated", "--json"]).output() {
        Ok(output) if output.status.success() => match parse_outdated(&output.stdout) {
            Ok(result) => result,
            Err(error) => {
                eprintln!("failed to parse brew outdated --json: {error}");
                (Vec::new(), Vec::new())
            }
        },
        Ok(output) => {
            eprintln!(
                "brew outdated --json failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
            (Vec::new(), Vec::new())
        }
        Err(error) => {
            eprintln!("failed to run brew outdated: {error}");
            (Vec::new(), Vec::new())
        }
    }
}

pub fn update() -> String {
    match Command::new("brew").arg("update").output() {
        Ok(output) if output.status.success() => "brew update finished.".to_string(),
        Ok(output) => format!(
            "brew update failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ),
        Err(error) => format!("failed to run brew: {error}"),
    }
}

fn uninstall_batch(names: &[String], kind: PackageKind) -> (String, bool) {
    let mut command = Command::new("brew");
    command.arg("uninstall");
    if kind == PackageKind::Cask {
        command.arg("--cask");
    }
    command.args(names);
    match command.output() {
        Ok(output) if output.status.success() => (
            format!(
                "uninstalled {} {}",
                if kind == PackageKind::Cask {
                    "cask(s)"
                } else {
                    "formula(e)"
                },
                names.join(", ")
            ),
            true,
        ),
        Ok(output) => (
            format!(
                "brew uninstall failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
            false,
        ),
        Err(error) => (format!("failed to run brew: {error}"), false),
    }
}

pub fn uninstall(keys: &[PackageKey]) -> (String, Vec<PackageKey>) {
    let formulae: Vec<String> = keys
        .iter()
        .filter(|(kind, _)| *kind == PackageKind::Formula)
        .map(|(_, name)| name.clone())
        .collect();
    let casks: Vec<String> = keys
        .iter()
        .filter(|(kind, _)| *kind == PackageKind::Cask)
        .map(|(_, name)| name.clone())
        .collect();

    let mut messages = Vec::new();
    let mut removed = Vec::new();

    if !formulae.is_empty() {
        let (message, succeeded) = uninstall_batch(&formulae, PackageKind::Formula);
        messages.push(message);
        if succeeded {
            removed.extend(
                formulae
                    .into_iter()
                    .map(|name| (PackageKind::Formula, name)),
            );
        }
    }
    if !casks.is_empty() {
        let (message, succeeded) = uninstall_batch(&casks, PackageKind::Cask);
        messages.push(message);
        if succeeded {
            removed.extend(casks.into_iter().map(|name| (PackageKind::Cask, name)));
        }
    }
    if messages.is_empty() {
        messages.push("nothing to uninstall".to_string());
    }

    (messages.join(" "), removed)
}

pub fn snapshot() -> PackageSnapshot {
    let (outdated_formulae, outdated_casks) = outdated();
    PackageSnapshot {
        formulae: packages(PackageKind::Formula),
        casks: packages(PackageKind::Cask),
        outdated_formulae,
        outdated_casks,
    }
}
