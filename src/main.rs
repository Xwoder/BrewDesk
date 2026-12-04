slint::include_modules!();

use slint::{Model, ModelRc, SharedString, VecModel};
use std::process::Command;
use std::rc::Rc;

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

fn filtered(model: &Rc<VecModel<SharedString>>, query: &str) -> Vec<SharedString> {
    let query = query.trim().to_lowercase();
    model
        .iter()
        .filter(|name| name.to_lowercase().contains(&query))
        .collect()
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;

    let all_formulae = Rc::new(VecModel::from(brew_list("--formula")));
    let all_casks = Rc::new(VecModel::from(brew_list("--cask")));

    ui.set_formulae(ModelRc::from(all_formulae.clone()));
    ui.set_casks(ModelRc::from(all_casks.clone()));
    ui.set_formula_count(all_formulae.row_count() as i32);
    ui.set_cask_count(all_casks.row_count() as i32);

    let ui_weak = ui.as_weak();
    let formulae = all_formulae.clone();
    let casks = all_casks.clone();
    ui.on_search_changed(move |text| {
        let Some(ui) = ui_weak.upgrade() else {
            return;
        };

        let formula_list = filtered(&formulae, &text);
        let cask_list = filtered(&casks, &text);

        ui.set_formula_count(formula_list.len() as i32);
        ui.set_cask_count(cask_list.len() as i32);
        ui.set_formulae(ModelRc::from(Rc::new(VecModel::from(formula_list))));
        ui.set_casks(ModelRc::from(Rc::new(VecModel::from(cask_list))));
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

            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = status_ui.upgrade() {
                    ui.set_update_running(false);
                    ui.set_update_status(message.into());
                }
            });
        });
    });

    ui.run()
}
