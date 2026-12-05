mod brew;
mod model;
mod ui;

use iced::Task;
use model::{
    Message, Operation, PackageKey, PackageKind, PackageSnapshot, State, UpgradeJob,
};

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

fn run_upgrade(keys: Vec<PackageKey>, greedy: bool) -> Task<Message> {
    let requested = keys.clone();
    run_blocking(
        move || {
            let (message, upgraded) = brew::upgrade(&keys, greedy);
            let snapshot = brew::snapshot();
            (message, requested, upgraded, snapshot)
        },
        (
            "upgrade thread failed".to_string(),
            Vec::new(),
            Vec::new(),
            PackageSnapshot::default(),
        ),
        |(message, requested, upgraded, snapshot)| {
            Message::UpgradeFinished(message, requested, upgraded, snapshot)
        },
    )
}

fn next_queued_upgrade(state: &mut State) -> Task<Message> {
    if let Some(job) = state.upgrade_queue.pop_front() {
        state.busy = Some(Operation::Upgrade);
        state.update_status = "Upgrading...".to_string();
        state.active_upgrade = job.keys.iter().cloned().collect();
        run_upgrade(job.keys, job.greedy)
    } else {
        Task::none()
    }
}

fn start_upgrade(state: &mut State, keys: Vec<PackageKey>) -> Task<Message> {
    if keys.is_empty() {
        return Task::none();
    }
    for key in &keys {
        state.selected_packages.remove(key);
    }
    let greedy = state.greedy;

    if state.busy.is_some() {
        let count = keys.len();
        state
            .upgrade_queue
            .push_back(UpgradeJob { keys, greedy });
        state.update_status = format!("Queued {count} package(s) for upgrade");
        return Task::none();
    }

    state.busy = Some(Operation::Upgrade);
    state.update_status = "Upgrading...".to_string();
    state.active_upgrade = keys.iter().cloned().collect();
    run_upgrade(keys, greedy)
}

fn boot() -> (State, Task<Message>) {
    let state = State {
        all_formulae: brew::packages(PackageKind::Formula),
        all_casks: brew::packages(PackageKind::Cask),
        outdated_cache: brew::outdated_cache(),
        update_status: "Ready".to_string(),
        theme_mode: iced::theme::Mode::Light,
        ..State::default()
    };
    (state, iced::system::theme().map(Message::ThemeChanged))
}

fn update(state: &mut State, message: Message) -> Task<Message> {
    match message {
        Message::SearchChanged(text) => state.search_text = text,
        Message::OutdatedToggled(value) => {
            state.outdated_only = value;
            if !value {
                state.greedy = false;
            }
        }
        Message::GreedyToggled(value) => {
            if state.outdated_only {
                state.greedy = value;
            }
        }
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
                    let outdated_cache = brew::outdated_cache();
                    (message, outdated_cache)
                },
                ("update thread failed".to_string(), Default::default()),
                |(message, outdated_cache)| Message::UpdateFinished(message, outdated_cache),
            )
        }
        Message::UpdateFinished(message, outdated_cache) => {
            state.busy = None;
            state.update_status = message;
            state.outdated_cache = outdated_cache;
            return next_queued_upgrade(state);
        }
        Message::UpgradeRequested => {
            let selections: Vec<_> = state.selected_packages.iter().cloned().collect();
            return start_upgrade(state, selections);
        }
        Message::UpgradeFinished(message, requested, upgraded, snapshot) => {
            state.busy = None;
            state.active_upgrade.clear();
            state.update_status = message;
            state.all_formulae = snapshot.formulae;
            state.all_casks = snapshot.casks;
            state.outdated_cache = snapshot.outdated;
            for key in &requested {
                if !upgraded.contains(key) {
                    state.selected_packages.insert(key.clone());
                }
            }
            state.hovered_package = None;
            return next_queued_upgrade(state);
        }
        Message::RowUpgradeRequested(key) => return start_upgrade(state, vec![key]),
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
            state.outdated_cache = snapshot.outdated;
            for key in &removed {
                state.selected_packages.remove(key);
            }
            state.hovered_package = None;
            return next_queued_upgrade(state);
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
