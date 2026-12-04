slint::include_modules!();

use serde::Deserialize;
use slint::{Model, ModelRc, SharedString, VecModel};
use std::collections::HashSet;
use std::process::Command;
use std::rc::Rc;

#[derive(Deserialize)]
struct OutdatedEntry {
    name: String,
}

#[derive(Deserialize)]
struct OutdatedReport {
    formulae: Vec<OutdatedEntry>,
    casks: Vec<OutdatedEntry>,
}

struct Package {
    name: SharedString,
    version: SharedString,
}

fn brew_list(kind: &str) -> Vec<Package> {
    match Command::new("brew").args(["list", kind, "--versions"]).output() {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| {
                let mut parts = line.split_whitespace();
                let name = parts.next()?;
                let version: SharedString = parts.collect::<Vec<_>>().join(", ").into();
                Some(Package {
                    name: name.into(),
                    version,
                })
            })
            .collect(),
        Ok(output) => {
            eprintln!(
                "brew list {} failed: {}",
                kind,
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

fn brew_outdated() -> (Vec<SharedString>, Vec<SharedString>) {
    match Command::new("brew").args(["outdated", "--json"]).output() {
        Ok(output) if output.status.success() => {
            match serde_json::from_slice::<OutdatedReport>(&output.stdout) {
                Ok(report) => (
                    report
                        .formulae
                        .into_iter()
                        .map(|entry| entry.name.into())
                        .collect(),
                    report
                        .casks
                        .into_iter()
                        .map(|entry| entry.name.into())
                        .collect(),
                ),
                Err(error) => {
                    eprintln!("failed to parse brew outdated --json: {error}");
                    (Vec::new(), Vec::new())
                }
            }
        }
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

fn string_model(items: Vec<SharedString>) -> ModelRc<SharedString> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

fn filtered_packages(
    names: &ModelRc<SharedString>,
    versions: &ModelRc<SharedString>,
    query: &str,
    outdated: &HashSet<SharedString>,
    outdated_only: bool,
) -> (Vec<SharedString>, Vec<SharedString>) {
    let mut name_result = Vec::new();
    let mut version_result = Vec::new();
    for row in 0..names.row_count() {
        let Some(name) = names.row_data(row) else {
            continue;
        };
        if !name.to_lowercase().contains(query) {
            continue;
        }
        if outdated_only && !outdated.contains(&name) {
            continue;
        }
        if let Some(version) = versions.row_data(row) {
            name_result.push(name);
            version_result.push(version);
        }
    }
    (name_result, version_result)
}

fn refresh(ui: &AppWindow) {
    let query = ui.get_search_text().trim().to_lowercase();
    let outdated_only = ui.get_outdated_only();
    let outdated_formulae: HashSet<SharedString> =
        ui.get_outdated_formulae().iter().collect();
    let outdated_casks: HashSet<SharedString> = ui.get_outdated_casks().iter().collect();

    let (formula_names, formula_versions) = filtered_packages(
        &ui.get_all_formulae(),
        &ui.get_all_version_formulae(),
        &query,
        &outdated_formulae,
        outdated_only,
    );
    let (cask_names, cask_versions) = filtered_packages(
        &ui.get_all_casks(),
        &ui.get_all_version_casks(),
        &query,
        &outdated_casks,
        outdated_only,
    );

    ui.set_formula_count(formula_names.len() as i32);
    ui.set_cask_count(cask_names.len() as i32);
    ui.set_formulae(string_model(formula_names));
    ui.set_version_formulae(string_model(formula_versions));
    ui.set_casks(string_model(cask_names));
    ui.set_version_casks(string_model(cask_versions));
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;

    let formulae = brew_list("--formula");
    let casks = brew_list("--cask");
    ui.set_all_formulae(string_model(
        formulae.iter().map(|package| package.name.clone()).collect(),
    ));
    ui.set_all_version_formulae(string_model(
        formulae.into_iter().map(|package| package.version).collect(),
    ));
    ui.set_all_casks(string_model(
        casks.iter().map(|package| package.name.clone()).collect(),
    ));
    ui.set_all_version_casks(string_model(
        casks.into_iter().map(|package| package.version).collect(),
    ));
    let (outdated_formulae, outdated_casks) = brew_outdated();
    ui.set_outdated_formulae(string_model(outdated_formulae));
    ui.set_outdated_casks(string_model(outdated_casks));

    refresh(&ui);

    let ui_weak = ui.as_weak();
    ui.on_filter_changed(move || {
        if let Some(ui) = ui_weak.upgrade() {
            refresh(&ui);
        }
    });

    let ui_weak_update = ui.as_weak();
    ui.on_update_requested(move || {
        let Some(ui) = ui_weak_update.upgrade() else {
            return;
        };
        if ui.get_update_running() {
            return;
        }

        ui.set_update_running(true);
        ui.set_update_status("Updating Homebrew...".into());

        let status_ui = ui.as_weak();
        std::thread::spawn(move || {
            let message = match Command::new("brew").arg("update").output() {
                Ok(output) if output.status.success() => "brew update finished.".to_string(),
                Ok(output) => format!(
                    "brew update failed: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ),
                Err(error) => format!("failed to run brew: {error}"),
            };
            let (new_outdated_formulae, new_outdated_casks) = brew_outdated();

            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = status_ui.upgrade() {
                    ui.set_update_running(false);
                    ui.set_update_status(message.into());
                    ui.set_outdated_formulae(string_model(new_outdated_formulae));
                    ui.set_outdated_casks(string_model(new_outdated_casks));
                    refresh(&ui);
                }
            });
        });
    });

    ui.run()
}
