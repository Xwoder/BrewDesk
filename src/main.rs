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

fn run_upgrade(job_id: u64, keys: Vec<PackageKey>, greedy: bool) -> Task<Message> {
    let requested = keys.clone();
    let fallback_requested = requested.clone();
    run_blocking(
        move || {
            let (message, upgraded) = brew::upgrade(&keys, greedy);
            (message, requested, upgraded)
        },
        (
            "upgrade thread failed".to_string(),
            fallback_requested,
            Vec::new(),
        ),
        move |(message, requested, upgraded)| {
            Message::UpgradeFinished(job_id, message, requested, upgraded)
        },
    )
}

fn run_refresh(status: String) -> Task<Message> {
    run_blocking(
        brew::snapshot,
        PackageSnapshot::default(),
        move |snapshot| Message::RefreshFinished(status, snapshot),
    )
}

fn spawn_upgrade(state: &mut State, keys: Vec<PackageKey>, greedy: bool) -> Task<Message> {
    let job_id = state.next_upgrade_job_id;
    state.next_upgrade_job_id += 1;
    state
        .active_upgrade_tasks
        .insert(job_id, keys.iter().cloned().collect());

    let count = state.active_upgrade_tasks.len();
    state.update_status = if count == 1 {
        "Upgrading...".to_string()
    } else {
        format!("Upgrading {count} batches...")
    };
    run_upgrade(job_id, keys, greedy)
}

fn start_queued_upgrades(state: &mut State) -> Task<Message> {
    let queued: Vec<UpgradeJob> = state.upgrade_queue.drain(..).collect();
    if queued.is_empty() {
        return Task::none();
    }

    let mut tasks = Vec::with_capacity(queued.len());
    for job in queued {
        tasks.push(spawn_upgrade(state, job.keys, job.greedy));
    }
    Task::batch(tasks)
}

fn start_upgrade(state: &mut State, keys: Vec<PackageKey>) -> Task<Message> {
    if keys.is_empty() {
        return Task::none();
    }
    for key in &keys {
        state.selected_packages.remove(key);
    }
    let greedy = state.greedy;

    if state.busy.is_some() || state.refreshing {
        let count = keys.len();
        state
            .upgrade_queue
            .push_back(UpgradeJob { keys, greedy });
        state.update_status = format!("Queued {count} package(s) for upgrade");
        return Task::none();
    }

    spawn_upgrade(state, keys, greedy)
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
            if state.is_busy() {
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
            return start_queued_upgrades(state);
        }
        Message::UpgradeRequested => {
            let selections: Vec<_> = state.selected_packages.iter().cloned().collect();
            return start_upgrade(state, selections);
        }
        Message::UpgradeFinished(job_id, message, requested, upgraded) => {
            state.active_upgrade_tasks.remove(&job_id);
                    for key in &requested {
                if !upgraded.contains(key) {
                    state.selected_packages.insert(key.clone());
                }
            }
            state.hovered_package = None;

            let remaining = state.active_upgrade_tasks.len();
            state.update_status = if remaining == 0 {
                format!("{message} Refreshing...")
            } else {
                format!("{message} {remaining} upgrade batch(es) still running")
            };

            if remaining == 0 && state.busy.is_none() && !state.refreshing {
                state.refreshing = true;
                return run_refresh(message);
            }
            return Task::none();
        }
        Message::RefreshFinished(message, snapshot) => {
            state.refreshing = false;
            state.update_status = message;
            state.all_formulae = snapshot.formulae;
            state.all_casks = snapshot.casks;
            state.outdated_cache = snapshot.outdated;
            return start_queued_upgrades(state);
        }
        Message::RowUpgradeRequested(key) => return start_upgrade(state, vec![key]),
        Message::UninstallRequested => {
            if state.is_busy() || state.selected_packages.is_empty() {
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
            return start_queued_upgrades(state);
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
        // Leave the native appearance unset so macOS keeps sending theme changes.
        .run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_tracks_system_changes() {
        use iced::theme::Mode;
        let mut state = State::default();
        for mode in [Mode::Dark, Mode::Light, Mode::Dark, Mode::None] {
            let _ = update(&mut state, Message::ThemeChanged(mode));
            assert_eq!(ui::theme(&state).extended_palette().is_dark, mode == Mode::Dark);
        }
    }

    #[test]
    fn concurrent_upgrades_are_tracked_for_spinners() {
        let mut state = State::default();
        let first = (PackageKind::Formula, "first".to_string());
        let second = (PackageKind::Formula, "second".to_string());

        let _ = start_upgrade(&mut state, vec![first.clone()]);
        let _ = start_upgrade(&mut state, vec![second.clone()]);

        assert_eq!(state.active_upgrade_tasks.len(), 2);
        assert!(state
            .active_upgrade_tasks
            .values()
            .any(|keys| keys.contains(&first)));
        assert!(state
            .active_upgrade_tasks
            .values()
            .any(|keys| keys.contains(&second)));
    }
}
