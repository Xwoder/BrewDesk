use crate::model::{Message, Operation, OutdatedEntry, Package, PackageKey, State};
use iced::widget::{
    Column, Space, button, checkbox, column, container, mouse_area, row, scrollable, text,
    text_input,
};
use iced::{Border, Color, Element, Length, Shadow, Vector, alignment::Vertical, color};
use iced_aw::{ContextMenu, Spinner};
use std::collections::{HashMap, HashSet};

pub fn view(state: &State) -> Element<'_, Message> {
    let busy = state.is_busy();
    let selected = state.selected_packages.len();
    let outdated = state.outdated();
    let formulae = filtered(&state.all_formulae, state, &outdated.formulae);
    let casks = filtered(&state.all_casks, state, &outdated.casks);
    let total = state.all_formulae.len() + state.all_casks.len();
    let header = row![
        container(text(">_").font(iced::Font::MONOSPACE).size(20))
            .padding([8, 10])
            .style(accent),
        text("BrewDesk").size(25),
        text(format!("{total} installed")).size(13).style(muted),
        Space::new().width(Length::Fill),
        button(
            text(if state.busy == Some(Operation::Update) {
                "Updating..."
            } else {
                "Update Homebrew"
            })
            .size(14)
        )
        .padding([9, 15])
        .style(action)
        .on_press_maybe((!busy).then_some(Message::UpdateRequested)),
    ]
    .spacing(12)
    .align_y(Vertical::Center);

    let toolbar = row![
        text_input("Search packages...", &state.search_text)
            .on_input(Message::SearchChanged)
            .padding(11)
            .size(15),
        checkbox(state.outdated_only)
            .label("Outdated only")
            .text_size(14)
            .on_toggle(Message::OutdatedToggled),
        checkbox(state.greedy)
            .label("--greedy")
            .text_size(14)
            .on_toggle_maybe(state.outdated_only.then_some(Message::GreedyToggled)),
    ]
    .spacing(18)
    .align_y(Vertical::Center);

    let panels = row![
        list(
            "Formulae",
            formulae,
            &outdated.formulae,
            state.hovered_package.as_ref(),
            &state.active_upgrade_tasks,
            &state.selected_packages
        ),
        list(
            "Casks",
            casks,
            &outdated.casks,
            state.hovered_package.as_ref(),
            &state.active_upgrade_tasks,
            &state.selected_packages
        ),
    ]
    .spacing(16)
    .height(Length::Fill);

    let actions = row![
        text(format!("{selected} selected")).size(14),
        Space::new().width(Length::Fill),
        button(
            text(if state.busy == Some(Operation::Uninstall) {
                "Uninstalling..."
            } else {
                "Uninstall"
            })
            .size(14)
        )
        .padding([9, 16])
        .style(destructive)
        .on_press_maybe((selected > 0 && !busy).then_some(Message::UninstallRequested)),
        button(text("Upgrade selected").size(14))
            .padding([9, 16])
            .style(action)
            .on_press_maybe(
                (selected > 0 && state.busy.is_none() && !state.refreshing)
                    .then_some(Message::UpgradeRequested)
            ),
    ]
    .spacing(12)
    .align_y(Vertical::Center);
    let status = row![
        text(if busy { "Working" } else { "Idle" })
            .size(12)
            .style(text::primary),
        text(&state.update_status).size(12).style(muted),
    ]
    .spacing(12);

    let content = column![header, toolbar, panels, actions, status]
        .padding([18, 22])
        .spacing(16);
    iced::widget::themer(Some(theme(state)), content)
        .background(|theme| theme.palette().background.into())
        .text_color(|theme| theme.palette().text)
        .into()
}

fn muted(theme: &iced::Theme) -> text::Style {
    text::Style {
        color: Some(if theme.extended_palette().is_dark {
            color!(0xadbcc8)
        } else {
            color!(0x536577)
        }),
    }
}

fn action(theme: &iced::Theme, status: button::Status) -> button::Style {
    let mut style = button::primary(theme, status);
    if !theme.extended_palette().is_dark {
        style.background = Some(
            match status {
                button::Status::Active => color!(0xc9f2e7),
                button::Status::Hovered => color!(0xace9d9),
                button::Status::Pressed => color!(0x90ddca),
                button::Status::Disabled => color!(0xeaf0f2),
            }
            .into(),
        );
        style.text_color = if status == button::Status::Disabled {
            color!(0x687881)
        } else {
            color!(0x075d50)
        };
    }
    style
}

fn destructive(theme: &iced::Theme, status: button::Status) -> button::Style {
    if theme.extended_palette().is_dark {
        return button::danger(theme, status);
    }
    let mut style = action(theme, status);
    if status != button::Status::Disabled {
        style.background = Some(
            match status {
                button::Status::Hovered => color!(0xffd9d9),
                button::Status::Pressed => color!(0xffcccc),
                _ => color!(0xffeeee),
            }
            .into(),
        );
        style.text_color = color!(0xa33036);
    }
    style
}

fn accent(theme: &iced::Theme) -> container::Style {
    let palette = theme.extended_palette();
    let pair = if palette.is_dark {
        palette.primary.base
    } else {
        palette.primary.weak
    };
    container::Style {
        background: Some(pair.color.into()),
        text_color: Some(pair.text),
        border: iced::border::rounded(10),
        ..Default::default()
    }
}

pub fn theme(state: &State) -> iced::Theme {
    let dark = state.theme_mode == iced::theme::Mode::Dark;
    iced::Theme::custom(
        "BrewDesk",
        iced::theme::Palette {
            background: if dark {
                color!(0x111a21)
            } else {
                color!(0xf7fafb)
            },
            text: if dark {
                color!(0xe8f0f4)
            } else {
                color!(0x192d39)
            },
            primary: if dark {
                color!(0x61d9bd)
            } else {
                color!(0x007763)
            },
            ..if dark {
                iced::Theme::Dark.palette()
            } else {
                iced::Theme::Light.palette()
            }
        },
    )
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
    title: &'static str,
    packages: Vec<&'a Package>,
    outdated: &[OutdatedEntry],
    hovered_package: Option<&PackageKey>,
    active_upgrade_tasks: &HashMap<u64, HashSet<PackageKey>>,
    selected_packages: &'a HashSet<PackageKey>,
) -> Element<'a, Message> {
    let count = packages.len();
    let latest_versions: HashMap<&str, &str> = outdated
        .iter()
        .filter_map(|entry| {
            entry
                .current_version
                .as_deref()
                .map(|version| (entry.name.as_str(), version))
        })
        .collect();

    let mut rows = packages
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
                        text(package.name.clone())
                            .size(15)
                            .width(Length::FillPortion(3)),
                        text(version)
                            .size(13)
                            .width(Length::FillPortion(2))
                            .align_x(iced::alignment::Horizontal::Right)
                            .style(if latest_versions.contains_key(package.name.as_str()) {
                                text::primary
                            } else {
                                muted
                            }),
                    ]
                    .spacing(12)
                    .align_y(Vertical::Center)
                    .padding(iced::padding::vertical(9).horizontal(8).right(16)),
                )
                .width(Length::Fill)
                .style(move |theme: &iced::Theme| container::Style {
                    border: iced::border::rounded(7),
                    background: if is_selected {
                        Some(
                            if theme.extended_palette().is_dark {
                                theme.extended_palette().primary.weak.color
                            } else {
                                color!(0xe3f8f1)
                            }
                            .into(),
                        )
                    } else if is_hovered {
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
                                    button::Status::Hovered | button::Status::Pressed => {
                                        Some(theme.extended_palette().background.weak.color.into())
                                    }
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

    if rows.is_empty() {
        rows.push(
            container(text("No packages to display").size(14).style(muted))
                .center_x(Length::Fill)
                .padding(24)
                .into(),
        );
    }
    let heading = row![
        text(title).size(19),
        container(text(count.to_string()).size(12))
            .padding([3, 9])
            .style(accent),
        Space::new().width(Length::Fill),
        text("Version").size(12).style(muted),
    ]
    .spacing(9)
    .padding([4, 10])
    .align_y(Vertical::Center);

    container(
        column![
            heading,
            iced::widget::rule::horizontal(1),
            scrollable(Column::with_children(rows).spacing(2)).height(Length::Fill)
        ]
        .spacing(8),
    )
    .padding(12)
    .height(Length::Fill)
    .width(Length::FillPortion(1))
    .style(|theme: &iced::Theme| {
        let dark = theme.extended_palette().is_dark;
        container::Style {
            background: Some(if dark { color!(0x1b2832) } else { Color::WHITE }.into()),
            border: Border {
                color: if dark {
                    color!(0x30424f)
                } else {
                    color!(0xdbe4e9)
                },
                width: 1.,
                radius: 14.into(),
            },
            ..Default::default()
        }
    })
    .into()
}
