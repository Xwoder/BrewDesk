mod brew;
mod model;
mod ui;
use iced::Task;
use model::*;
use std::time::Instant;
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

fn background<T: Send + 'static>(
    f: impl FnOnce() -> ResultOf<T> + Send + 'static,
    map: impl FnOnce(ResultOf<T>) -> Message + Send + 'static,
) -> Task<Message> {
    run_blocking(f, Err("Background worker stopped".into()), map)
}
fn boot() -> (State, Task<Message>) {
    let mut s = State::default();
    let load = reload(&mut s);
    (
        s,
        Task::batch([load, iced::system::theme().map(Message::SystemTheme)]),
    )
}
fn reload(s: &mut State) -> Task<Message> {
    s.loading = true;
    s.error = None;
    s.checked = None;
    s.latest.clear();
    s.detail = None;
    background(brew::installed, Message::Loaded)
}
fn dispatch(s: &mut State) -> Task<Message> {
    let running = s
        .pending()
        .filter(|r| matches!(r.phase, Phase::Running(_)))
        .count();
    let limit = if s.pending().all(|r| r.job.action.upgrade()) {
        2
    } else {
        1
    };
    let mut tasks = vec![];
    for (id, r) in s
        .history
        .iter_mut()
        .enumerate()
        .filter(|(_, r)| matches!(r.phase, Phase::Queued))
        .take(limit - running)
    {
        r.phase = Phase::Running(Instant::now());
        let job = r.job.clone();
        tasks.push(background(
            move || brew::execute(&job),
            move |result| Message::Finished(id, result),
        ));
    }
    Task::batch(tasks)
}
fn request(s: &mut State, mut job: Job, confirmed: bool) -> Task<Message> {
    if s.busy() && !(s.can_upgrade() && job.action.upgrade()) {
        return Task::none();
    }
    match &job.action {
        Action::Upgrade(_) | Action::Uninstall | Action::Install => {
            job.keys.retain(|k| {
                !s.locked(k)
                    && match job.action {
                        Action::Upgrade(_) => s.latest.contains_key(k),
                        Action::Install => brew::valid_name(&k.1) && !s.installed.contains_key(k),
                        _ => s.installed.contains_key(k),
                    }
            });
            if job.keys.is_empty() {
                return Task::none();
            }
            job.keys.sort();
            job.keys.dedup();
        }
        Action::Import(path) | Action::Export(path)
            if !std::path::Path::new(path).is_absolute() =>
        {
            return Task::none();
        }
        _ => (),
    }
    if !confirmed
        && matches!(
            job.action,
            Action::Uninstall
                | Action::Install
                | Action::Cleanup
                | Action::Import(_)
                | Action::Export(_)
        )
    {
        s.confirm = Some(job);
        return Task::none();
    }
    if job.keys.is_empty() {
        s.history.push(Record {
            job,
            phase: Phase::Queued,
        })
    } else {
        for k in &job.keys {
            s.selected.remove(k);
        }
        for kind in [Kind::Formula, Kind::Cask] {
            let keys: Vec<_> = job.keys.iter().filter(|k| k.0 == kind).cloned().collect();
            if !keys.is_empty() {
                s.history.push(Record {
                    job: Job {
                        action: job.action.clone(),
                        keys,
                    },
                    phase: Phase::Queued,
                })
            }
        }
    }
    dispatch(s)
}
fn update(s: &mut State, m: Message) -> Task<Message> {
    if s.confirm.is_some()
        && !matches!(
            m,
            Message::Cancel
                | Message::Confirm
                | Message::SystemTheme(_)
                | Message::Info(..)
                | Message::Found(..)
        )
    {
        return Task::none();
    }
    match m {
        Message::SystemTheme(mode) => s.system_mode = mode,
        Message::SetAppearance(choice) => s.appearance = choice,
        Message::Navigate(page) => {
            s.page = page;
            s.detail = None;
            s.query.clear();
        }
        Message::Filter(q) => s.query = q,
        Message::Greedy(g) if !s.busy() => {
            s.greedy = g;
            return reload(s);
        }
        Message::SortBy(sort) => {
            s.reverse = s.sort == sort && !s.reverse;
            s.sort = sort;
        }
        Message::Select(k, on) => {
            if on && !s.locked(&k) {
                s.selected.insert(k);
            } else {
                s.selected.remove(&k);
            }
        }
        Message::SelectVisible(on) => {
            let keys: Vec<_> = s
                .visible()
                .into_iter()
                .filter(|k| !s.locked(k))
                .cloned()
                .collect();
            for k in keys {
                if on {
                    s.selected.insert(k);
                } else {
                    s.selected.remove(&k);
                }
            }
        }
        Message::Reload if !s.busy() => return reload(s),
        Message::Loaded(Ok(v)) => {
            s.installed = v;
            s.selected.retain(|k| s.installed.contains_key(k));
            let greedy = s.greedy;
            return background(move || brew::outdated(greedy), Message::Checked);
        }
        Message::Checked(Ok(mut v)) => {
            v.retain(|k, _| s.installed.contains_key(k));
            s.latest = v;
            s.checked = Some(Instant::now());
            s.loading = false;
        }
        Message::Loaded(Err(e)) | Message::Checked(Err(e)) => {
            s.loading = false;
            s.error = Some(e)
        }
        Message::Request(job) => return request(s, job, false),
        Message::Cancel => s.confirm = None,
        Message::Confirm => {
            if let Some(job) = s.confirm.take() {
                return request(s, job, true);
            }
        }
        Message::Finished(id, result) => {
            let record = &mut s.history[id];
            let Phase::Running(start) = record.phase else {
                return Task::none();
            };
            let ok = result.is_ok();
            if ok && record.job.action.upgrade() {
                for key in &record.job.keys {
                    s.latest.remove(key);
                }
            }
            if !ok && matches!(record.job.action, Action::Uninstall | Action::Upgrade(_)) {
                s.selected.extend(record.job.keys.clone());
            }
            record.phase = Phase::Done(
                ok,
                format!(
                    "{:.1}s    {}",
                    start.elapsed().as_secs_f32(),
                    result.unwrap_or_else(|e| e)
                ),
            );
            if s.pending().next().is_some() {
                return dispatch(s);
            }
            if !matches!(
                s.history[id].job.action,
                Action::Usage | Action::Preview | Action::Export(_)
            ) {
                return reload(s);
            }
        }
        Message::Clear if !s.busy() => s.history.clear(),
        Message::Details(k) => {
            s.detail = Some((k.clone(), "Loading…".into()));
            let key = k.clone();
            return background(
                move || brew::info(&key),
                move |v| Message::Info(k, v.unwrap_or_else(|e| e)),
            );
        }
        Message::Info(key, info) => {
            if s.detail.as_ref().is_some_and(|(k, _)| k == &key) {
                s.detail = Some((key, info))
            }
        }
        Message::Close => s.detail = None,
        Message::Search(q) => {
            s.search = q;
            s.matches.clear();
            s.discovery_status.clear();
        }
        Message::Find if brew::valid_name(&s.search) => {
            let q = s.search.clone();
            let query = q.clone();
            s.discovery_status = "Searching…".into();
            return background(move || brew::search(&query), move |r| Message::Found(q, r));
        }
        Message::Found(q, r) if q == s.search => match r {
            Ok(keys) => {
                s.discovery_status = format!("{} results", keys.len());
                s.matches = keys
            }
            Err(e) => s.discovery_status = e,
        },
        Message::Path(p) => s.path = p,
        _ => (),
    }
    Task::none()
}
fn main() -> iced::Result {
    iced::application(boot, update, ui::view)
        .title("BrewDesk")
        .window(iced::window::Settings {
            size: iced::Size::new(1100., 720.),
            min_size: Some(iced::Size::new(960., 560.)),
            ..Default::default()
        })
        .subscription(|_| iced::system::theme_changes().map(Message::SystemTheme))
        .run()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(n: &str) -> Key {
        (Kind::Formula, n.into())
    }
    fn sample() -> State {
        let mut s = State::default();
        for name in ["a", "b", "c"] {
            s.installed.insert(key(name), "1".into());
            s.latest.insert(key(name), "2".into());
        }
        s
    }
    fn apply(s: &mut State, m: Message) {
        let _ = update(s, m);
    }
    #[test]
    fn appearance_tracks_system_changes() {
        let mut s = State::default();
        for mode in [
            iced::theme::Mode::Dark,
            iced::theme::Mode::Light,
            iced::theme::Mode::None,
        ] {
            apply(&mut s, Message::SystemTheme(mode));
            assert_eq!(
                ui::theme(&s).extended_palette().is_dark,
                mode == iced::theme::Mode::Dark
            );
        }
    }
    #[test]
    fn manual_appearance_overrides_system_until_auto_is_selected() {
        use iced::theme::Mode;
        let mut s = State::default();
        for (choice, system, dark) in [
            (Appearance::Light, Mode::Dark, false),
            (Appearance::Dark, Mode::Light, true),
        ] {
            apply(&mut s, Message::SetAppearance(choice));
            assert_eq!(ui::theme(&s).extended_palette().is_dark, dark);
            apply(&mut s, Message::SystemTheme(system));
            assert_eq!(ui::theme(&s).extended_palette().is_dark, dark);
            apply(&mut s, Message::SetAppearance(Appearance::System));
            assert_eq!(ui::theme(&s).extended_palette().is_dark, !dark);
        }
    }
    #[test]
    fn selection_and_confirmation_include_hidden_rows() {
        let mut s = sample();
        apply(&mut s, Message::SelectVisible(true));
        apply(&mut s, Message::Filter("B".into()));
        apply(&mut s, Message::SelectVisible(false));
        assert_eq!(s.selected.len(), 2);
        assert!(!s.selected.contains(&key("b")));
        let job = Job {
            action: Action::Uninstall,
            keys: s.selected.iter().cloned().collect(),
        };
        apply(&mut s, Message::Request(job.clone()));
        assert!(s.history.is_empty());
        assert_eq!(s.confirm.as_ref().unwrap().keys.len(), 2);
        apply(&mut s, Message::Cancel);
        assert!(s.history.is_empty());
        apply(&mut s, Message::Request(job));
        apply(&mut s, Message::Confirm);
        assert_eq!(s.pending().count(), 1);
    }
    #[test]
    fn concurrent_upgrades_are_bounded_and_deduplicated() {
        let mut s = sample();
        for name in ["a", "b", "c", "a"] {
            apply(
                &mut s,
                Message::Request(Job {
                    action: Action::Upgrade(false),
                    keys: vec![key(name)],
                }),
            );
        }
        assert_eq!(s.history.len(), 3);
        assert!(matches!(s.history[2].phase, Phase::Queued));
        apply(&mut s, Message::Finished(0, Ok("done".into())));
        assert!(matches!(s.history[2].phase, Phase::Running(_)));
        assert!(s.targets(true).is_empty());
        apply(&mut s, Message::Finished(1, Err("failed".into())));
        assert!(s.selected.contains(&key("b")));
        assert!(!s.loading);
        apply(&mut s, Message::Finished(2, Ok("done".into())));
        assert!(s.loading);
    }
    #[test]
    fn refresh_failure_keeps_packages_and_does_not_claim_current() {
        let mut s = sample();
        apply(&mut s, Message::Reload);
        apply(&mut s, Message::Loaded(Err("missing brew".into())));
        assert_eq!(s.installed.len(), 3);
        assert!(s.checked.is_none() && s.error.is_some() && !s.busy());
    }
    #[test]
    fn mixed_uninstall_is_serial() {
        let mut s = sample();
        s.installed.insert((Kind::Cask, "a".into()), "2".into());
        let keys = s.installed.keys().cloned().collect();
        apply(
            &mut s,
            Message::Request(Job {
                action: Action::Uninstall,
                keys,
            }),
        );
        apply(&mut s, Message::Confirm);
        assert!(matches!(s.history[1].phase, Phase::Queued));
        apply(&mut s, Message::Finished(0, Ok("done".into())));
        assert!(matches!(s.history[1].phase, Phase::Running(_)));
    }
    #[test]
    fn late_details_do_not_replace_newer_selection() {
        let mut s = sample();
        apply(&mut s, Message::Details(key("b")));
        apply(&mut s, Message::Info(key("a"), "old".into()));
        assert_eq!(s.detail.unwrap().0, key("b"));
    }
}
