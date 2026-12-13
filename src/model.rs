use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub enum Kind {
    Formula,
    Cask,
}
impl Kind {
    pub fn flag(self) -> &'static str {
        match self {
            Self::Formula => "--formula",
            Self::Cask => "--cask",
        }
    }
}
pub type Key = (Kind, String);
pub type Versions = HashMap<Key, String>;
pub type ResultOf<T> = Result<T, String>;

#[derive(Deserialize)]
pub struct Entry {
    pub name: String,
    pub current_version: Option<String>,
}
#[derive(Deserialize)]
pub struct Report {
    pub formulae: Vec<Entry>,
    pub casks: Vec<Entry>,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    #[default]
    All,
    Outdated,
    Formulae,
    Casks,
    Discover,
    Activity,
    Settings,
}
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Name,
    Installed,
    Latest,
    Type,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Update,
    Upgrade(bool),
    Uninstall,
    Install,
    Export(String),
    Import(String),
    Preview,
    Cleanup,
    Usage,
}
impl Action {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Update => "Update Homebrew",
            Self::Upgrade(_) => "Upgrade",
            Self::Uninstall => "Uninstall",
            Self::Install => "Install",
            Self::Export(_) => "Export Brewfile",
            Self::Import(_) => "Import Brewfile",
            Self::Preview => "Preview cleanup",
            Self::Cleanup => "Clean up",
            Self::Usage => "Disk usage",
        }
    }
    pub fn upgrade(&self) -> bool {
        matches!(self, Self::Upgrade(_))
    }
}
#[derive(Clone, Debug)]
pub struct Job {
    pub action: Action,
    pub keys: Vec<Key>,
}
#[derive(Debug)]
pub enum Phase {
    Queued,
    Running(Instant),
    Done(bool, String),
}
pub struct Record {
    pub job: Job,
    pub phase: Phase,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Default)]
pub struct State {
    pub installed: Versions,
    pub latest: Versions,
    pub checked: Option<Instant>,
    pub loading: bool,
    pub error: Option<String>,
    pub page: Page,
    pub query: String,
    pub greedy: bool,
    pub sort: Sort,
    pub reverse: bool,
    pub selected: HashSet<Key>,
    pub history: Vec<Record>,
    pub confirm: Option<Job>,
    pub system_mode: iced::theme::Mode,
    pub appearance: Appearance,
    pub detail: Option<(Key, String)>,
    pub search: String,
    pub matches: Vec<Key>,
    pub discovery_status: String,
    pub path: String,
}
impl State {
    pub fn visible(&self) -> Vec<&Key> {
        let q = self.query.trim().to_lowercase();
        let mut keys: Vec<_> = self
            .installed
            .keys()
            .filter(|k| match self.page {
                Page::Outdated => self.latest.contains_key(*k),
                Page::Formulae => k.0 == Kind::Formula,
                Page::Casks => k.0 == Kind::Cask,
                _ => true,
            })
            .filter(|k| k.1.to_lowercase().contains(&q))
            .collect();
        keys.sort_unstable_by(|a, b| {
            match self.sort {
                Sort::Name => a.1.cmp(&b.1),
                Sort::Installed => self.installed[*a].cmp(&self.installed[*b]),
                Sort::Latest => self.latest.get(*a).cmp(&self.latest.get(*b)),
                Sort::Type => a.0.cmp(&b.0),
            }
            .then(a.cmp(b))
        });
        if self.reverse {
            keys.reverse()
        }
        keys
    }
    pub fn pending(&self) -> impl Iterator<Item = &Record> {
        self.history
            .iter()
            .filter(|r| !matches!(r.phase, Phase::Done(..)))
    }
    pub fn busy(&self) -> bool {
        self.loading || self.pending().next().is_some()
    }
    pub fn can_upgrade(&self) -> bool {
        !self.loading && self.pending().all(|r| r.job.action.upgrade())
    }
    pub fn locked(&self, key: &Key) -> bool {
        self.pending().any(|r| r.job.keys.contains(key))
    }
    pub fn targets(&self, all: bool) -> Vec<Key> {
        let mut keys: Vec<_> = self
            .latest
            .keys()
            .filter(|k| (all || self.selected.contains(*k)) && !self.locked(k))
            .cloned()
            .collect();
        keys.sort();
        keys
    }
}
#[derive(Clone, Debug)]
pub enum Message {
    SystemTheme(iced::theme::Mode),
    SetAppearance(Appearance),
    Navigate(Page),
    Filter(String),
    Greedy(bool),
    SortBy(Sort),
    Select(Key, bool),
    SelectVisible(bool),
    Reload,
    Loaded(ResultOf<Versions>),
    Checked(ResultOf<Versions>),
    Request(Job),
    Cancel,
    Confirm,
    Finished(usize, ResultOf<String>),
    Clear,
    Details(Key),
    Info(Key, String),
    Close,
    Search(String),
    Find,
    Found(String, ResultOf<Vec<Key>>),
    Path(String),
}
