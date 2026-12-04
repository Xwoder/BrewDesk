use iced::widget::{
    button, checkbox, column, container, mouse_area, row, scrollable, text,
    text_input, Column, Space,
};
use iced::{color, padding, Element, Length, Size, Task};
use serde::Deserialize;
use std::collections::HashSet;
use std::process::Command;

#[derive(Clone, Debug)]
struct Package {
    name: String,
    version: String,
}

#[derive(Deserialize)]
struct OutdatedEntry {
    name: String,
}

#[derive(Deserialize)]
struct OutdatedReport {
    formulae: Vec<OutdatedEntry>,
    casks: Vec<OutdatedEntry>,
}

#[derive(Default)]
struct State {
    all_formulae: Vec<Package>,
    all_casks: Vec<Package>,
    outdated_formulae: Vec<String>,
    outdated_casks: Vec<String>,
    search_text: String,
    outdated_only: bool,
    update_running: bool,
    uninstall_running: bool,
    update_status: String,
    theme_mode: iced::theme::Mode,
    hovered_package: Option<(bool, String)>,
    selected_packages: HashSet<(bool, String)>,
}

#[derive(Clone, Debug)]
enum Message {
    SearchChanged(String),
    OutdatedToggled(bool),
    UpdateRequested,
    UpdateFinished(String, Vec<String>, Vec<String>),
    UninstallRequested,
    UninstallFinished(String, Vec<Package>, Vec<Package>, Vec<String>, Vec<String>),
    ThemeChanged(iced::theme::Mode),
    PackageHovered(bool, String, bool),
    PackageSelected(bool, String, bool),
}

fn brew_packages(kind: &str) -> Vec<Package> {
    match Command::new("brew").args(["list", kind, "--versions"]).output() {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| {
                let mut parts = line.split_whitespace();
                let name = parts.next()?;
                Some(Package {
                    name: name.to_string(),
                    version: parts.collect::<Vec<_>>().join(", "),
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

fn brew_outdated() -> (Vec<String>, Vec<String>) {
    match Command::new("brew").args(["outdated", "--json"]).output() {
        Ok(output) if output.status.success() => {
            match serde_json::from_slice::<OutdatedReport>(&output.stdout) {
                Ok(report) => (
                    report.formulae.into_iter().map(|entry| entry.name).collect(),
                    report.casks.into_iter().map(|entry| entry.name).collect(),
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

fn brew_uninstall(names: &[String], is_cask: bool) -> String {
    let mut command = Command::new("brew");
    command.arg("uninstall");
    if is_cask {
        command.arg("--cask");
    }
    command.args(names);
    match command.output() {
        Ok(output) if output.status.success() => format!(
            "uninstalled {} {}",
            if is_cask { "cask(s)" } else { "formula(e)" },
            names.join(", ")
        ),
        Ok(output) => format!(
            "brew uninstall failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ),
        Err(error) => format!("failed to run brew: {error}"),
    }
}

fn boot() -> (State, Task<Message>) {
    let (outdated_formulae, outdated_casks) = brew_outdated();
    let state = State {
        all_formulae: brew_packages("--formula"),
        all_casks: brew_packages("--cask"),
        outdated_formulae,
        outdated_casks,
        update_status: "Ready".to_string(),
        theme_mode: iced::theme::Mode::Light,
        ..State::default()
    };
    (state, iced::system::theme().map(Message::ThemeChanged))
}

fn update(state: &mut State, message: Message) -> Task<Message> {
    match message {
        Message::SearchChanged(text) => state.search_text = text,
        Message::OutdatedToggled(value) => state.outdated_only = value,
        Message::ThemeChanged(mode) => state.theme_mode = mode,
        Message::PackageHovered(is_cask, name, entered) => {
            let key = (is_cask, name);
            state.hovered_package = if entered {
                Some(key)
            } else if state.hovered_package.as_ref() == Some(&key) {
                None
            } else {
                state.hovered_package.clone()
            };
        }
        Message::PackageSelected(is_cask, name, selected) => {
            let key = (is_cask, name);
            if selected {
                state.selected_packages.insert(key);
            } else {
                state.selected_packages.remove(&key);
            }
        }
        Message::UpdateRequested => {
            if state.update_running {
                return Task::none();
            }
            state.update_running = true;
            state.update_status = "Updating Homebrew...".to_string();

            return Task::perform(
                async {
                    let (sender, receiver) = iced::futures::channel::oneshot::channel();
                    std::thread::spawn(move || {
                        let message = match Command::new("brew").arg("update").output() {
                            Ok(output) if output.status.success() => {
                                "brew update finished.".to_string()
                            }
                            Ok(output) => format!(
                                "brew update failed: {}",
                                String::from_utf8_lossy(&output.stderr).trim()
                            ),
                            Err(error) => format!("failed to run brew: {error}"),
                        };
                        let (formulae, casks) = brew_outdated();
                        let _ = sender.send((message, formulae, casks));
                    });
                    receiver.await.unwrap_or_else(|_| {
                        ("update thread failed".to_string(), Vec::new(), Vec::new())
                    })
                },
                |(message, formulae, casks)| Message::UpdateFinished(message, formulae, casks),
            );
        }
        Message::UpdateFinished(message, formulae, casks) => {
            state.update_running = false;
            state.update_status = message;
            state.outdated_formulae = formulae;
            state.outdated_casks = casks;
        }
        Message::UninstallRequested => {
            if state.uninstall_running || state.selected_packages.is_empty() {
                return Task::none();
            }
            state.uninstall_running = true;
            state.update_status = "Uninstalling...".to_string();

            let selections: Vec<(bool, String)> =
                state.selected_packages.iter().cloned().collect();

            return Task::perform(
                async move {
                    let (sender, receiver) = iced::futures::channel::oneshot::channel();
                    std::thread::spawn(move || {
                        let formulae: Vec<String> = selections
                            .iter()
                            .filter(|(is_cask, _)| !is_cask)
                            .map(|(_, name)| name.clone())
                            .collect();
                        let casks: Vec<String> = selections
                            .iter()
                            .filter(|(is_cask, _)| *is_cask)
                            .map(|(_, name)| name.clone())
                            .collect();

                        let mut messages = Vec::new();
                        if !formulae.is_empty() {
                            messages.push(brew_uninstall(&formulae, false));
                        }
                        if !casks.is_empty() {
                            messages.push(brew_uninstall(&casks, true));
                        }
                        if messages.is_empty() {
                            messages.push("nothing to uninstall".to_string());
                        }

                        let all_formulae = brew_packages("--formula");
                        let all_casks = brew_packages("--cask");
                        let (outdated_formulae, outdated_casks) = brew_outdated();
                        let _ = sender.send((
                            messages.join(" "),
                            all_formulae,
                            all_casks,
                            outdated_formulae,
                            outdated_casks,
                        ));
                    });
                    receiver.await.unwrap_or_else(|_| {
                        (
                            "uninstall thread failed".to_string(),
                            Vec::new(),
                            Vec::new(),
                            Vec::new(),
                            Vec::new(),
                        )
                    })
                },
                |(message, formulae, casks, outdated_formulae, outdated_casks)| {
                    Message::UninstallFinished(
                        message,
                        formulae,
                        casks,
                        outdated_formulae,
                        outdated_casks,
                    )
                },
            );
        }
        Message::UninstallFinished(
            message,
            all_formulae,
            all_casks,
            outdated_formulae,
            outdated_casks,
        ) => {
            state.uninstall_running = false;
            state.update_status = message;
            state.all_formulae = all_formulae;
            state.all_casks = all_casks;
            state.outdated_formulae = outdated_formulae;
            state.outdated_casks = outdated_casks;
            state.selected_packages.clear();
            state.hovered_package = None;
        }
    }
    Task::none()
}

fn subscription(_state: &State) -> iced::Subscription<Message> {
    iced::system::theme_changes().map(Message::ThemeChanged)
}

fn theme(state: &State) -> iced::Theme {
    match state.theme_mode {
        iced::theme::Mode::Dark => iced::Theme::Dark,
        iced::theme::Mode::Light | iced::theme::Mode::None => iced::Theme::Light,
    }
}

fn filtered<'a>(packages: &'a [Package], state: &State, outdated: &[String]) -> Vec<&'a Package> {
    let query = state.search_text.trim().to_lowercase();
    packages
        .iter()
        .filter(|package| package.name.to_lowercase().contains(&query))
        .filter(|package| !state.outdated_only || outdated.iter().any(|name| name == &package.name))
        .collect()
}

fn list<'a>(
    title: String,
    packages: Vec<&'a Package>,
    is_cask: bool,
    hovered_package: Option<&(bool, String)>,
    selected_packages: &'a HashSet<(bool, String)>,
) -> Column<'a, Message> {
    let rows = packages
        .into_iter()
        .map(|package| {
            let is_hovered = hovered_package
                .is_some_and(|(cask, name)| *cask == is_cask && name == &package.name);
            let name = package.name.clone();
            let name_for_toggle = name.clone();
            let is_selected = selected_packages.contains(&(is_cask, name.clone()));

            mouse_area(
                container(
                    row![
                        checkbox(is_selected)
                            .on_toggle(move |selected| Message::PackageSelected(
                                is_cask,
                                name_for_toggle.clone(),
                                selected,
                            )),
                        text(package.name.clone()).width(Length::Fill),
                        text(package.version.clone()).color(color!(0x6b7280)),
                    ]
                    .spacing(12)
                    .padding(padding::vertical(6).horizontal(8).right(16)),
                )
                .width(Length::Fill)
                .style(move |theme: &iced::Theme| container::Style {
                    background: if is_hovered {
                        Some(theme.extended_palette().background.weak.color.into())
                    } else {
                        None
                    },
                    ..Default::default()
                }),
            )
            .on_enter(Message::PackageHovered(is_cask, name.clone(), true))
            .on_exit(Message::PackageHovered(is_cask, name, false))
            .into()
        })
        .collect::<Vec<Element<'a, Message>>>();

    column![text(title).size(18), scrollable(Column::with_children(rows)).height(Length::Fill)]
        .spacing(8)
        .padding(14)
        .height(Length::Fill)
        .width(Length::FillPortion(1))
}

fn view(state: &State) -> Element<'_, Message> {
    let header = container(
        row![
            text("BrewDesk").size(26),
            Space::new().width(Length::Fill),
            text("Local Homebrew packages").size(14),
        ]
        .padding([20, 24]),
    )
    .style(|theme: &iced::Theme| container::Style {
        background: Some(theme.palette().text.into()),
        text_color: Some(theme.palette().background),
        ..Default::default()
    });

    let toolbar = column![
        row![
            checkbox(state.outdated_only)
                .label("Outdated only")
                .on_toggle(Message::OutdatedToggled),
            Space::new().width(Length::Fill),
            button(if state.uninstall_running {
                "Uninstalling..."
            } else {
                "Uninstall"
            })
            .on_press_maybe(
                if state.selected_packages.is_empty() || state.uninstall_running {
                    None
                } else {
                    Some(Message::UninstallRequested)
                },
            )
            .style(|theme: &iced::Theme, status: button::Status| {
                let danger = theme.extended_palette().danger;
                let pair = match status {
                    button::Status::Disabled => danger.weak,
                    button::Status::Hovered | button::Status::Pressed => danger.strong,
                    button::Status::Active => danger.base,
                };
                button::Style {
                    background: Some(pair.color.into()),
                    text_color: pair.text,
                    ..Default::default()
                }
            }),
            button(if state.update_running {
                "Updating..."
            } else {
                "Update"
            })
            .on_press(Message::UpdateRequested),
        ]
        .spacing(12),
        text_input("Filter by name...", &state.search_text).on_input(Message::SearchChanged),
    ]
    .spacing(8)
    .padding([12, 20]);

    let formula_count = filtered(&state.all_formulae, state, &state.outdated_formulae).len();
    let cask_count = filtered(&state.all_casks, state, &state.outdated_casks).len();
    let panels = row![
        list(
            format!("Formulae ({formula_count})"),
            filtered(&state.all_formulae, state, &state.outdated_formulae),
            false,
            state.hovered_package.as_ref(),
            &state.selected_packages,
        ),
        list(
            format!("Casks ({cask_count})"),
            filtered(&state.all_casks, state, &state.outdated_casks),
            true,
            state.hovered_package.as_ref(),
            &state.selected_packages,
        ),
    ]
    .spacing(16)
    .padding(16)
    .height(Length::Fill);

    let status = container(text(&state.update_status).size(12))
        .style(|theme: &iced::Theme| container::Style {
            background: Some(theme.extended_palette().background.weak.color.into()),
            ..Default::default()
        })
        .padding([6, 20])
        .width(Length::Fill);

    column![header, toolbar, panels, status]
        .spacing(0)
        .into()
}

fn main() -> iced::Result {
    iced::application(boot, update, view)
        .title("BrewDesk - Homebrew Packages")
        .window_size(Size::new(900.0, 620.0))
        .subscription(subscription)
        .theme(theme)
        .run()
}
