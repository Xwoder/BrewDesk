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

fn brew_list(kind: &str) -> Vec<SharedString> {
    match Command::new("brew").args(["list", kind]).output() {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(SharedString::from)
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

fn refresh(ui: &AppWindow) {
    let query = ui.get_search_text().trim().to_lowercase();
    let outdated_only = ui.get_outdated_only();
    let outdated_formulae: HashSet<SharedString> =
        ui.get_outdated_formulae().iter().collect();
    let outdated_casks: HashSet<SharedString> = ui.get_outdated_casks().iter().collect();

    let formula_list: Vec<SharedString> = ui
        .get_all_formulae()
        .iter()
        .filter(|name| name.to_lowercase().contains(&query))
        .filter(|name| !outdated_only || outdated_formulae.contains(name))
        .collect();
    let cask_list: Vec<SharedString> = ui
        .get_all_casks()
        .iter()
        .filter(|name| name.to_lowercase().contains(&query))
        .filter(|name| !outdated_only || outdated_casks.contains(name))
        .collect();

    ui.set_formula_count(formula_list.len() as i32);
    ui.set_cask_count(cask_list.len() as i32);
    ui.set_formulae(string_model(formula_list));
    ui.set_casks(string_model(cask_list));
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;

    ui.set_all_formulae(string_model(brew_list("--formula")));
    ui.set_all_casks(string_model(brew_list("--cask")));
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
