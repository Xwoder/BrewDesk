mod brew;
mod model;
mod ui;

use iced::Task;
use model::{Message, Operation, PackageKind, PackageSnapshot, State};

fn run_blocking<T, F, M>(job: F, fallback: T, map: M) -> Task<Message>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
    M: FnOnce(T) -> Message + Send + 'static,
{
    Task::perform(
        async move {
            let (sender, receiver) = iced::futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let _ = sender.send(job());
            });
            receiver.await.unwrap_or(fallback)
        },
        map,
    )
}

fn boot() -> (State, Task<Message>) {
    let (outdated_formulae, outdated_casks) = brew::outdated();
    let state = State {
        all_formulae: brew::packages(PackageKind::Formula),
        all_casks: brew::packages(PackageKind::Cask),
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
        Message::PackageHovered(key, entered) => {
            state.hovered_package = if entered {
                Some(key)
            } else if state.hovered_package.as_ref() == Some(&key) {
                None
            } else {
                state.hovered_package.clone()
            };
        }
        Message::PackageSelected(key, selected) => {
            if selected {
                state.selected_packages.insert(key);
            } else {
                state.selected_packages.remove(&key);
            }
        }
        Message::UpdateRequested => {
            if state.busy.is_some() {
                return Task::none();
            }
            state.busy = Some(Operation::Update);
            state.update_status = "Updating Homebrew...".to_string();

            return run_blocking(
                || {
                    let message = brew::update();
                    let (outdated_formulae, outdated_casks) = brew::outdated();
                    (message, outdated_formulae, outdated_casks)
                },
                ("update thread failed".to_string(), Vec::new(), Vec::new()),
                |(message, formulae, casks)| Message::UpdateFinished(message, formulae, casks),
            )
        }
        Message::UpdateFinished(message, outdated_formulae, outdated_casks) => {
            state.busy = None;
            state.update_status = message;
            state.outdated_formulae = outdated_formulae;
            state.outdated_casks = outdated_casks;
        }
        Message::UninstallRequested => {
            if state.busy.is_some() || state.selected_packages.is_empty() {
                return Task::none();
            }
            state.busy = Some(Operation::Uninstall);
            state.update_status = "Uninstalling...".to_string();

            let selections: Vec<_> = state.selected_packages.iter().cloned().collect();

            return run_blocking(
                move || {
                    let (message, removed) = brew::uninstall(&selections);
                    let snapshot = brew::snapshot();
                    (message, removed, snapshot)
                },
                (
                    "uninstall thread failed".to_string(),
                    Vec::new(),
                    PackageSnapshot::default(),
                ),
                |(message, removed, snapshot)| {
                    Message::UninstallFinished(message, removed, snapshot)
                },
            )
        }
        Message::UninstallFinished(message, removed, snapshot) => {
            state.busy = None;
            state.update_status = message;
            state.all_formulae = snapshot.formulae;
            state.all_casks = snapshot.casks;
            state.outdated_formulae = snapshot.outdated_formulae;
            state.outdated_casks = snapshot.outdated_casks;
            for key in &removed {
                state.selected_packages.remove(key);
            }
            state.hovered_package = None;
        }
    }
    Task::none()
}

fn subscription(_state: &State) -> iced::Subscription<Message> {
    iced::system::theme_changes().map(Message::ThemeChanged)
}

fn main() -> iced::Result {
    iced::application(boot, update, ui::view)
        .title("BrewDesk - Homebrew Packages")
        .window_size(iced::Size::new(900.0, 620.0))
        .subscription(subscription)
        .theme(ui::theme)
        .run()
}
