use crate::model::*;
use std::process::Command;

fn run(args: &[&str]) -> ResultOf<String> {
    output(args, false)
}
fn output(args: &[&str], include_stderr: bool) -> ResultOf<String> {
    let out = Command::new("brew")
        .args(args)
        .output()
        .map_err(|e| format!("Cannot start brew. Check your PATH. {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    if out.status.success() {
        if include_stderr {
            Ok(format!(
                "{}\n{}",
                stdout.trim(),
                String::from_utf8_lossy(&out.stderr).trim()
            ))
        } else {
            Ok(stdout.trim().to_owned())
        }
    } else {
        Err(format!(
            "brew {} ({})\n{}\n{}",
            args.join(" "),
            out.status,
            String::from_utf8_lossy(&out.stderr).trim(),
            stdout.trim()
        ))
    }
}
pub fn installed() -> ResultOf<Versions> {
    let mut packages = Versions::new();
    for kind in [Kind::Formula, Kind::Cask] {
        for line in run(&["list", kind.flag(), "--versions"])?.lines() {
            let mut parts = line.split_whitespace();
            if let Some(name) = parts.next() {
                packages.insert(
                    (kind, name.to_owned()),
                    parts.collect::<Vec<_>>().join(", "),
                );
            }
        }
    }
    Ok(packages)
}
pub fn outdated(greedy: bool) -> ResultOf<Versions> {
    let mut args = vec!["outdated", "--json"];
    if greedy {
        args.push("--greedy")
    }
    parse(&run(&args)?)
}
fn parse(json: &str) -> ResultOf<Versions> {
    let report: Report =
        serde_json::from_str(json).map_err(|e| format!("Invalid outdated report: {e}"))?;
    let mut versions = Versions::new();
    for (kind, entries) in [(Kind::Formula, report.formulae), (Kind::Cask, report.casks)] {
        for entry in entries {
            versions.insert(
                (kind, entry.name),
                entry.current_version.unwrap_or_else(|| "Unknown".into()),
            );
        }
    }
    Ok(versions)
}
pub fn info(key: &Key) -> ResultOf<String> {
    run(&["info", key.0.flag(), &key.1])
}
pub fn search(query: &str) -> ResultOf<Vec<Key>> {
    let mut keys = Vec::new();
    for kind in [Kind::Formula, Kind::Cask] {
        match run(&["search", kind.flag(), query]) {
            Ok(output) => keys.extend(
                output
                    .split_whitespace()
                    .filter(|s| valid_name(s))
                    .map(|s| (kind, s.to_owned())),
            ),
            Err(e)
                if e.contains("No formulae or casks found")
                    || e.contains("No formula or cask found") => {}
            Err(e) => return Err(e),
        }
    }
    Ok(keys)
}
pub fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('-')
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"@._+-/".contains(&c))
}
pub fn execute(job: &Job) -> ResultOf<String> {
    let file;
    let mut args = match &job.action {
        Action::Update => vec!["update"],
        Action::Upgrade(greedy) => {
            let mut args = vec!["upgrade", job.keys[0].0.flag()];
            if *greedy && job.keys[0].0 == Kind::Cask {
                args.push("--greedy")
            }
            args
        }
        Action::Install => vec!["install", job.keys[0].0.flag()],
        Action::Uninstall => vec!["uninstall", job.keys[0].0.flag()],
        Action::Import(path) => {
            file = format!("--file={path}");
            vec!["bundle", "install", "--no-upgrade", &file]
        }
        Action::Export(path) => {
            file = format!("--file={path}");
            vec!["bundle", "dump", &file]
        }
        Action::Preview => vec!["cleanup", "--dry-run"],
        Action::Cleanup => vec!["cleanup"],
        Action::Usage => {
            let mut paths = vec![
                run(&["--cellar"])?,
                run(&["--caskroom"])?,
                run(&["--cache"])?,
            ];
            paths.retain(|p| std::path::Path::new(p).is_dir());
            if paths.is_empty() {
                return Err("No Homebrew directories found".into());
            }
            let out = Command::new("du")
                .arg("-sh")
                .args(paths)
                .output()
                .map_err(|e| e.to_string())?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).into_owned());
            }
            return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
        }
    };
    args.extend(job.keys.iter().map(|k| k.1.as_str()));
    output(&args, true).map(|log| format!("$ brew {}\n{log}", args.join(" ")))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_kinds() {
        let v =
            parse(r#"{"formulae":[{"name":"x","current_version":"2"}],"casks":[{"name":"x"}]}"#)
                .unwrap();
        assert_eq!(v.len(), 2);
        assert!(parse("{}").is_err());
    }
}
