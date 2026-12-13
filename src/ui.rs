use crate::{brew, model::*};
use iced::{
    Element,
    Length::{Fill, FillPortion},
    Theme,
    alignment::Vertical,
    widget::{
        Column, Space, button, checkbox, column, container, radio, row, scrollable, svg, text,
        text_input, tooltip,
    },
};
use iced_aw::{ContextMenu, Spinner};
type View<'a> = Element<'a, Message>;
fn send(action: Action, keys: Vec<Key>) -> Message {
    Message::Request(Job { action, keys })
}
fn gap() -> Space {
    Space::new().width(Fill)
}
fn caption(label: &str) -> iced::widget::Text<'_> {
    text(label).size(12).style(muted)
}
fn flat(t: &Theme, status: button::Status) -> button::Style {
    let mut style = button::subtle(t, status);
    if status == button::Status::Active {
        style.background = None
    }
    style.border.radius = 6.into();
    style
}
fn muted(t: &Theme) -> text::Style {
    text::Style {
        color: Some(if t.extended_palette().is_dark {
            iced::color!(0xbec6d2)
        } else {
            iced::color!(0x566275)
        }),
    }
}
pub fn theme(s: &State) -> Theme {
    let dark = match s.appearance {
        Appearance::System => s.system_mode == iced::theme::Mode::Dark,
        Appearance::Light => false,
        Appearance::Dark => true,
    };
    let mut palette = if dark {
        Theme::Dark.palette()
    } else {
        Theme::Light.palette()
    };
    palette.primary = if dark {
        iced::color!(0x69afff)
    } else {
        iced::color!(0x0865cf)
    };
    palette.success = if dark {
        iced::color!(0x69e5af)
    } else {
        iced::color!(0x067447)
    };
    palette.danger = if dark {
        iced::color!(0xff8989)
    } else {
        iced::color!(0xbd283a)
    };
    Theme::custom("BrewDesk", palette)
}
pub fn view(s: &State) -> View<'_> {
    let body = if let Some(job) = &s.confirm {
        confirmation(job)
    } else {
        workspace(s)
    };
    iced::widget::themer(Some(theme(s)), body)
        .background(|t| t.palette().background.into())
        .text_color(|t| t.palette().text)
        .into()
}
fn workspace(s: &State) -> View<'_> {
    let count = s.installed.len();
    let formulae = s.installed.keys().filter(|k| k.0 == Kind::Formula).count();
    let updates = if s.checked.is_some() {
        s.latest.len().to_string()
    } else {
        "—".into()
    };
    let mut nav = column![
        text("BrewDesk").size(24),
        Space::new().height(12),
        caption("LIBRARY")
    ]
    .spacing(6);
    for (page, label, n) in [
        (Page::All, "All packages", count.to_string()),
        (Page::Outdated, "Outdated", updates),
        (Page::Formulae, "Formulae", formulae.to_string()),
        (Page::Casks, "Casks", (count - formulae).to_string()),
        (Page::Discover, "Discover", String::new()),
        (Page::Activity, "Activity", s.pending().count().to_string()),
        (Page::Settings, "Settings", String::new()),
    ] {
        if page == Page::Activity {
            nav = nav
                .push(Space::new().height(18))
                .push(caption("MANAGEMENT"));
        }
        let active = s.page == page;
        nav = nav.push(
            button(row![text(label).size(14), gap(), text(n).size(13)].align_y(Vertical::Center))
                .width(Fill)
                .padding(10)
                .on_press(Message::Navigate(page))
                .style(move |t, status| {
                    if active {
                        button::primary(t, status)
                    } else {
                        flat(t, status)
                    }
                }),
        );
    }
    let side = container(nav)
        .padding([22, 14])
        .width(188)
        .height(Fill)
        .style(container::rounded_box);
    let mut main = Column::new().spacing(14);
    if let Some(err) = &s.error {
        main = main.push(
            row![
                scrollable(text(err).size(13).style(text::danger))
                    .height(56)
                    .width(Fill),
                button("Retry").on_press_maybe((!s.busy()).then_some(Message::Reload))
            ]
            .spacing(10),
        );
    }
    main = main.push(if let Some((key, info)) = &s.detail {
        let mut header = row![
            button("Back")
                .style(button::secondary)
                .on_press(Message::Close),
            text(&key.1).size(20),
            gap()
        ]
        .spacing(12)
        .align_y(Vertical::Center);
        if s.latest.contains_key(key) {
            header = header.push(
                button("Upgrade").on_press_maybe(
                    (s.can_upgrade() && !s.locked(key))
                        .then(|| send(Action::Upgrade(s.greedy), vec![key.clone()])),
                ),
            );
        }
        column![
            header,
            scrollable(text(info).font(iced::Font::MONOSPACE).size(14)).height(Fill)
        ]
        .spacing(18)
        .into()
    } else {
        match s.page {
            Page::Activity => activity(s),
            Page::Settings => settings(s),
            Page::Discover => discover(s),
            _ => library(s),
        }
    });
    let pending = s.pending().count();
    let failed = s
        .history
        .iter()
        .filter(|r| matches!(r.phase, Phase::Done(false, _)))
        .count();
    let status = if s.loading {
        "Loading packages and updates…".to_string()
    } else if pending > 0 {
        format!("{pending} tasks pending")
    } else if s.error.is_some() {
        "Refresh failed".into()
    } else if let Some(t) = s.checked {
        format!(
            "{count} installed   ·   {} updates   ·   Checked {} min ago",
            s.latest.len(),
            t.elapsed().as_secs() / 60
        )
    } else {
        "Ready".into()
    };
    let log = if failed > 0 {
        format!("{failed} failed · View activity")
    } else if !s.history.is_empty() && !s.busy() {
        "Completed · View activity".into()
    } else {
        "View activity".into()
    };
    let footer = row![
        text(status).size(13).style(muted),
        gap(),
        button(text(log).size(13))
            .style(button::text)
            .on_press(Message::Navigate(Page::Activity))
    ]
    .align_y(Vertical::Center);
    column![
        row![side, container(main).width(Fill).height(Fill).padding(20)].height(Fill),
        container(footer)
            .padding([6, 18])
            .style(container::rounded_box)
    ]
    .into()
}
fn library<'a>(s: &'a State) -> View<'a> {
    let keys = s.visible();
    let visible = keys.iter().filter(|k| s.selected.contains(**k)).count();
    let eligible: Vec<_> = keys.iter().filter(|k| !s.locked(k)).collect();
    let all = !eligible.is_empty() && eligible.iter().all(|k| s.selected.contains(**k));
    let heading = |name, sort, width| {
        button(
            text(format!(
                "{}{}",
                name,
                if sort != s.sort {
                    ""
                } else if s.reverse {
                    " ↓"
                } else {
                    " ↑"
                }
            ))
            .size(13),
        )
        .width(FillPortion(width))
        .style(flat)
        .on_press(Message::SortBy(sort))
    };
    let header = row![
        checkbox(all)
            .size(17)
            .on_toggle_maybe((!eligible.is_empty()).then_some(Message::SelectVisible)),
        heading("Name", Sort::Name, 4),
        heading("Installed", Sort::Installed, 3),
        heading("Latest", Sort::Latest, 3),
        heading("Type", Sort::Type, 2),
        text("Status").size(13).width(84)
    ]
    .align_y(Vertical::Center)
    .spacing(8);
    let mut rows = Column::new().width(Fill);
    if keys.is_empty() {
        let msg = if s.loading {
            "Reading Homebrew…"
        } else if s.error.is_some() {
            "Package information unavailable"
        } else if s.installed.is_empty() {
            "No packages installed"
        } else if s.page == Page::Outdated && s.latest.is_empty() {
            "All packages are up to date"
        } else {
            "No matching packages"
        };
        rows = rows.push(container(text(msg).style(muted)).center_x(Fill).padding(36));
    }
    for key in keys {
        let selected = s.selected.contains(key);
        let locked = s.locked(key);
        let check: View = if locked {
            Spinner::new().width(17).height(17).into()
        } else {
            checkbox(selected)
                .size(17)
                .on_toggle(move |v| Message::Select(key.clone(), v))
                .into()
        };
        let latest = s.latest.get(key);
        let status = if locked {
            "Pending"
        } else if latest.is_some() {
            "Update"
        } else if s.checked.is_some() {
            "Current"
        } else {
            "—"
        };
        let version = |v: &'a str| {
            text(v)
                .size(13)
                .font(iced::Font::MONOSPACE)
                .width(FillPortion(3))
        };
        let cells = row![
            text(&key.1).size(14).width(FillPortion(4)),
            version(&s.installed[key]),
            version(latest.map(String::as_str).unwrap_or("—")),
            text(format!("{:?}", key.0)).size(13).width(FillPortion(2)),
            text(status).size(13).width(84).style(if latest.is_some() {
                text::success
            } else {
                muted
            })
        ]
        .align_y(Vertical::Center)
        .spacing(8);
        let base = row![
            check,
            button(cells)
                .padding([9, 0])
                .width(Fill)
                .on_press(Message::Details(key.clone()))
                .style(move |t, status| if selected {
                    button::secondary(t, status)
                } else {
                    flat(t, status)
                })
        ]
        .spacing(8)
        .align_y(Vertical::Center);
        let enabled = s.can_upgrade() && !locked && latest.is_some();
        rows = rows.push(ContextMenu::new(base, move || {
            container(button("Upgrade").on_press_maybe(
                enabled.then(|| send(Action::Upgrade(s.greedy), vec![key.clone()])),
            ))
            .padding(5)
            .style(container::rounded_box)
            .into()
        }));
    }
    let chosen = s.targets(false);
    let upgrades = s.targets(true);
    let title = match s.page {
        Page::Formulae => "Formulae",
        Page::Casks => "Casks",
        Page::Outdated => "Outdated",
        _ => "Installed packages",
    };
    let (icon, hint, next_theme): (&[u8], _, _) = match s.appearance {
        Appearance::System => (
            include_bytes!("../assets/icons/monitor.svg"),
            "Auto (system) · Switch to light",
            Appearance::Light,
        ),
        Appearance::Light => (
            include_bytes!("../assets/icons/sun.svg"),
            "Light · Switch to dark",
            Appearance::Dark,
        ),
        Appearance::Dark => (
            include_bytes!("../assets/icons/moon.svg"),
            "Dark · Follow system",
            Appearance::System,
        ),
    };
    let icon = svg(svg::Handle::from_memory(icon))
        .width(18)
        .height(18)
        .style(|theme: &Theme, _| svg::Style {
            color: Some(theme.palette().text),
        });
    let theme_button = tooltip(
        button(container(icon).center(30))
            .padding(0)
            .style(flat)
            .on_press(Message::SetAppearance(next_theme)),
        text(hint).size(13),
        tooltip::Position::Bottom,
    )
    .gap(5)
    .style(container::rounded_box);
    let hidden = s.selected.len() - visible;
    let selection = if hidden > 0 {
        format!("{} selected ({hidden} hidden)", s.selected.len())
    } else {
        format!("{} selected", s.selected.len())
    };
    column![
        row![
            text(title).size(23),
            gap(),
            theme_button,
            button("Check for updates")
                .style(button::secondary)
                .on_press_maybe((!s.busy()).then(|| send(Action::Update, vec![])))
        ]
        .spacing(10)
        .align_y(Vertical::Center),
        text_input("Search installed packages…", &s.query)
            .padding(10)
            .size(14)
            .on_input(Message::Filter),
        container(header)
            .padding(iced::padding::horizontal(8).right(20))
            .style(container::rounded_box),
        scrollable(container(rows).padding(iced::padding::horizontal(8).right(20))).height(Fill),
        row![
            text(selection).size(13),
            gap(),
            button(text("Uninstall").size(14))
                .style(button::danger)
                .on_press_maybe(
                    (!s.busy() && !s.selected.is_empty())
                        .then(|| send(Action::Uninstall, s.selected.iter().cloned().collect()))
                ),
            button(text(format!("Upgrade all ({})", upgrades.len())).size(14))
                .style(button::secondary)
                .on_press_maybe(
                    (s.can_upgrade() && !upgrades.is_empty())
                        .then(|| send(Action::Upgrade(s.greedy), upgrades))
                ),
            button(text(format!("Upgrade selected ({})", chosen.len())).size(14)).on_press_maybe(
                (s.can_upgrade() && !chosen.is_empty())
                    .then(|| send(Action::Upgrade(s.greedy), chosen))
            )
        ]
        .spacing(10)
        .align_y(Vertical::Center)
    ]
    .spacing(12)
    .height(Fill)
    .into()
}
fn confirmation(job: &Job) -> View<'_> {
    let warning = match &job.action {
        Action::Uninstall => {
            "All packages below will be removed, including hidden selections.".into()
        }
        Action::Cleanup => {
            "Homebrew will remove old versions and cached files. This cannot be undone.".into()
        }
        Action::Import(p) => format!(
            "Only import a trusted Brewfile. It can execute code and install software.\n{p}"
        ),
        Action::Export(p) => format!("Write the package list to {p}"),
        _ => "Homebrew will install the following software and its dependencies.".into(),
    };
    let names = job
        .keys
        .iter()
        .map(|(kind, name)| format!("{kind:?}    {name}"))
        .collect::<Vec<_>>()
        .join("\n");
    let danger = matches!(job.action, Action::Uninstall | Action::Cleanup);
    let dialog = column![
        text(format!("{}?", job.action.label())).size(23),
        text(warning),
        scrollable(text(names).size(14)).height(200),
        row![
            gap(),
            button("Cancel")
                .style(button::secondary)
                .on_press(Message::Cancel),
            button(job.action.label())
                .style(if danger {
                    button::danger
                } else {
                    button::primary
                })
                .on_press(Message::Confirm)
        ]
        .spacing(12)
    ]
    .spacing(16);
    container(
        container(dialog)
            .width(520)
            .padding(24)
            .style(container::rounded_box),
    )
    .center(Fill)
    .into()
}
fn activity(s: &State) -> View<'_> {
    let mut rows = column![row![
        text("Activity").size(24),
        gap(),
        button("Clear history")
            .style(button::secondary)
            .on_press_maybe((!s.busy()).then_some(Message::Clear))
    ]]
    .spacing(14);
    if s.history.is_empty() {
        rows = rows.push(caption("No tasks this session."));
    }
    for r in s.history.iter().rev() {
        let (status, log) = match &r.phase {
            Phase::Queued => ("Queued", ""),
            Phase::Running(_) => ("Running", ""),
            Phase::Done(ok, log) => (if *ok { "Completed" } else { "Failed" }, log.as_str()),
        };
        let names = r
            .job
            .keys
            .iter()
            .map(|k| k.1.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let mut head = row![
            text(r.job.action.label()),
            gap(),
            text(status).size(14).style(if status == "Failed" {
                text::danger
            } else {
                text::primary
            })
        ]
        .spacing(10);
        if status == "Failed" {
            head = head.push(
                button("Retry")
                    .on_press_maybe((!s.busy()).then(|| Message::Request(r.job.clone()))),
            );
        }
        rows = rows.push(
            container(
                column![
                    head,
                    text(names).size(14),
                    text(log).size(13).font(iced::Font::MONOSPACE)
                ]
                .spacing(6),
            )
            .padding(14)
            .style(container::rounded_box),
        );
    }
    scrollable(rows.padding(12)).height(Fill).into()
}
fn settings(s: &State) -> View<'_> {
    let action = |a: Action| {
        button(a.label())
            .style(button::secondary)
            .on_press_maybe((!s.busy()).then(|| send(a, vec![])))
    };
    let path = s.path.trim();
    let file = |a: Action| {
        button(a.label()).style(button::secondary).on_press_maybe(
            (!s.busy() && std::path::Path::new(path).is_absolute()).then(|| send(a, vec![])),
        )
    };
    let option = |label: &'static str, choice| {
        radio(label, choice, Some(s.appearance), Message::SetAppearance)
            .size(17)
            .text_size(15)
            .spacing(8)
    };
    let appearance = row![
        option("Auto (follow system)", Appearance::System),
        option("Light", Appearance::Light),
        option("Dark", Appearance::Dark),
    ]
    .spacing(26);
    scrollable(column![
        text("Settings").size(24),
        caption("APPEARANCE"),
        appearance,
        caption("UPDATES"),
 checkbox(s.greedy).label("Include auto-updating applications and latest casks (--greedy)").on_toggle_maybe((!s.busy()).then_some(Message::Greedy)),
 text("Brewfile").size(20),caption("Enter an absolute path. Export requires a new file. Import installs missing packages."),
 text_input("/path/to/Brewfile",&s.path).padding(10).on_input(Message::Path),
 row![file(Action::Export(path.into())),file(Action::Import(path.into()))].spacing(12),
 text("Storage").size(20),caption("See Activity for results. Preview old versions and cached files before removal."),
 row![action(Action::Usage),action(Action::Preview),action(Action::Cleanup)].spacing(12)].spacing(18).padding(10)).height(Fill).into()
}
fn discover(s: &State) -> View<'_> {
    let enabled = brew::valid_name(&s.search) && s.discovery_status != "Searching…";
    let mut results = Column::new().spacing(8);
    for k in &s.matches {
        let installed = s.installed.contains_key(k);
        results = results.push(
            row![
                button(text(&k.1))
                    .style(button::text)
                    .on_press(Message::Details(k.clone())),
                gap(),
                text(format!("{:?}", k.0)).size(14),
                button(if installed { "Installed" } else { "Install" }).on_press_maybe(
                    (!installed && !s.busy()).then(|| send(Action::Install, vec![k.clone()]))
                )
            ]
            .spacing(12)
            .align_y(Vertical::Center),
        );
    }
    column![
        text("Discover").size(24),
        row![
            text_input("Find a formula or cask…", &s.search)
                .padding(9)
                .on_input(Message::Search)
                .on_submit_maybe(enabled.then_some(Message::Find)),
            button("Search").on_press_maybe(enabled.then_some(Message::Find))
        ]
        .spacing(12),
        caption(&s.discovery_status),
        scrollable(results.padding(12)).height(Fill)
    ]
    .spacing(14)
    .into()
}
