use crate::model::{Message, Operation, OutdatedEntry, Package, PackageKey, State};
use std::collections::{HashMap, HashSet};
use iced::widget::{
    button, checkbox, column, container, mouse_area, row, scrollable, text, text_input, Column,
    Space,
};
use iced::{
    alignment::Vertical, color, Border, Color, Element, Length, Shadow, Vector,
};
use iced_aw::{ContextMenu, Spinner};

pub fn view(state: &State) -> Element<'_, Message> {
    let header = container(
        row![
            text("BrewDesk").size(26),
            Space::new().width(Length::Fill),
            text("Local Homebrew packages").size(14),
        ]
        .align_y(Vertical::Center)
        .padding([20, 24]),
    )
    .style(|theme: &iced::Theme| container::Style {
        background: Some(theme.palette().text.into()),
        text_color: Some(theme.palette().background),
        ..Default::default()
    });

    let busy = state.is_busy();
    let toolbar = column![
        row![
            checkbox(state.outdated_only)
                .label("Outdated only")
                .on_toggle(Message::OutdatedToggled),
            checkbox(state.greedy)
                .label("--greedy")
                .on_toggle_maybe(if state.outdated_only {
                    Some(Message::GreedyToggled)
                } else {
                    None
                }),
            Space::new().width(Length::Fill),
            button("Upgrade").on_press_maybe(
                if state.selected_packages.is_empty() {
                    None
                } else {
                    Some(Message::UpgradeRequested)
                },
            ),
            button(if state.busy == Some(Operation::Uninstall) {
                "Uninstalling..."
            } else {
                "Uninstall"
            })
            .on_press_maybe(
                if state.selected_packages.is_empty() || busy {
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
            button(if state.busy == Some(Operation::Update) {
                "Updating..."
            } else {
                "Update"
            })
            .on_press_maybe(if busy { None } else { Some(Message::UpdateRequested) }),
        ]
        .spacing(12)
        .align_y(Vertical::Center),
        text_input("Filter by name...", &state.search_text).on_input(Message::SearchChanged),
    ]
    .spacing(8)
    .padding([12, 20]);

    let outdated = state.outdated();
    let formula_count = filtered(&state.all_formulae, state, &outdated.formulae).len();
    let cask_count = filtered(&state.all_casks, state, &outdated.casks).len();
    let panels = row![
        list(
            format!("Formulae ({formula_count})"),
            filtered(&state.all_formulae, state, &outdated.formulae),
            &outdated.formulae,
            state.hovered_package.as_ref(),
            &state.active_upgrade_tasks,
            &state.selected_packages,
        ),
        list(
            format!("Casks ({cask_count})"),
            filtered(&state.all_casks, state, &outdated.casks),
            &outdated.casks,
            state.hovered_package.as_ref(),
            &state.active_upgrade_tasks,
            &state.selected_packages,
        ),
    ]
    .spacing(16)
    .padding(16)
    .align_y(Vertical::Center)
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

pub fn theme(state: &State) -> iced::Theme {
    match state.theme_mode {
        iced::theme::Mode::Dark => iced::Theme::Dark,
        iced::theme::Mode::Light | iced::theme::Mode::None => iced::Theme::Light,
    }
}

fn filtered<'a>(
    packages: &'a [Package],
    state: &State,
    outdated: &[OutdatedEntry],
) -> Vec<&'a Package> {
    let query = state.search_text.trim().to_lowercase();
    packages
        .iter()
        .filter(|package| package.name.to_lowercase().contains(&query))
        .filter(|package| {
            !state.outdated_only || outdated.iter().any(|entry| entry.name == package.name)
        })
        .collect()
}

fn list<'a>(
    title: String,
    packages: Vec<&'a Package>,
    outdated: &[OutdatedEntry],
    hovered_package: Option<&PackageKey>,
    active_upgrade_tasks: &HashMap<u64, HashSet<PackageKey>>,
    selected_packages: &'a HashSet<PackageKey>,
) -> Column<'a, Message> {
    let latest_versions: HashMap<&str, &str> = outdated
        .iter()
        .filter_map(|entry| {
            entry
                .current_version
                .as_deref()
                .map(|version| (entry.name.as_str(), version))
        })
        .collect();

    let rows = packages
        .into_iter()
        .map(|package| {
            let key: PackageKey = (package.kind, package.name.clone());
            let is_hovered = hovered_package == Some(&key);
            let is_selected = selected_packages.contains(&key);
            let is_upgrading = active_upgrade_tasks
                .values()
                .any(|keys| keys.contains(&key));
            let toggle_key = key.clone();
            let upgrade_key = key.clone();
            let exit_key = key.clone();
            let version = match latest_versions.get(package.name.as_str()) {
                Some(latest) if *latest != package.version => format!(
                    "{} {} {}",
                    package.version,
                    package.kind.outdated_operator(),
                    latest
                ),
                _ => package.version.clone(),
            };

            let leading: Element<'a, Message> = if is_upgrading {
                Spinner::new().width(18).height(18).into()
            } else {
                checkbox(is_selected)
                    .on_toggle(move |selected| {
                        Message::PackageSelected(toggle_key.clone(), selected)
                    })
                    .into()
            };

            let base = mouse_area(
                container(
                    row![
                        leading,
                        text(package.name.clone()).width(Length::Fill),
                        text(version).color(color!(0x6b7280)),
                    ]
                    .spacing(12)
                    .align_y(Vertical::Center)
                    .padding(iced::padding::vertical(6).horizontal(8).right(16)),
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
            .on_enter(Message::PackageHovered(key.clone(), true))
            .on_exit(Message::PackageHovered(exit_key, false));

            ContextMenu::new(base, move || {
                container(
                    button("Upgrade")
                        .padding([6, 12])
                        .on_press(Message::RowUpgradeRequested(upgrade_key.clone()))
                        .style(
                            |theme: &iced::Theme, status: button::Status| button::Style {
                                background: match status {
                                    button::Status::Hovered | button::Status::Pressed => Some(
                                        theme.extended_palette().background.weak.color.into(),
                                    ),
                                    _ => None,
                                },
                                text_color: theme.palette().text,
                                border: Border::default(),
                                ..Default::default()
                            },
                        ),
                )
                .padding(2)
                .style(|theme: &iced::Theme| container::Style {
                    background: Some(theme.palette().background.into()),
                    border: Border {
                        color: theme.extended_palette().background.strong.color,
                        width: 1.0,
                        radius: 4.0.into(),
                    },
                    shadow: Shadow {
                        color: Color {
                            a: 0.18,
                            ..theme.palette().text
                        },
                        offset: Vector::new(0.0, 2.0),
                        blur_radius: 6.0,
                    },
                    ..Default::default()
                })
                .into()
            })
            .into()
        })
        .collect::<Vec<Element<'a, Message>>>();

    column![
        text(title).size(18),
        scrollable(Column::with_children(rows)).height(Length::Fill)
    ]
    .spacing(8)
    .padding(14)
    .height(Length::Fill)
    .width(Length::FillPortion(1))
}
