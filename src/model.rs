use serde::Deserialize;
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PackageKind {
    Formula,
    Cask,
}

impl PackageKind {
    pub fn brew_flag(self) -> &'static str {
        match self {
            Self::Formula => "--formula",
            Self::Cask => "--cask",
        }
    }

    pub fn outdated_operator(self) -> &'static str {
        match self {
            Self::Formula => "<",
            Self::Cask => "!=",
        }
    }
}

pub type PackageKey = (PackageKind, String);

#[derive(Clone, Debug)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub kind: PackageKind,
}

#[derive(Clone, Debug, Deserialize)]
pub struct OutdatedEntry {
    pub name: String,
    #[serde(default)]
    pub current_version: Option<String>,
}

#[derive(Deserialize)]
struct OutdatedReport {
    formulae: Vec<OutdatedEntry>,
    casks: Vec<OutdatedEntry>,
}

pub fn parse_outdated(
    bytes: &[u8],
) -> Result<(Vec<OutdatedEntry>, Vec<OutdatedEntry>), serde_json::Error> {
    let report: OutdatedReport = serde_json::from_slice(bytes)?;
    Ok((report.formulae, report.casks))
}

#[derive(Clone, Debug, Default)]
pub struct OutdatedLists {
    pub formulae: Vec<OutdatedEntry>,
    pub casks: Vec<OutdatedEntry>,
}

#[derive(Clone, Debug, Default)]
pub struct OutdatedCache {
    pub normal: OutdatedLists,
    pub greedy: OutdatedLists,
}

#[derive(Clone, Debug, Default)]
pub struct PackageSnapshot {
    pub formulae: Vec<Package>,
    pub casks: Vec<Package>,
    pub outdated: OutdatedCache,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Update,
    Uninstall,
}

#[derive(Clone, Debug)]
pub struct UpgradeJob {
    pub keys: Vec<PackageKey>,
    pub greedy: bool,
}

#[derive(Default)]
pub struct State {
    pub all_formulae: Vec<Package>,
    pub all_casks: Vec<Package>,
    pub outdated_cache: OutdatedCache,
    pub search_text: String,
    pub outdated_only: bool,
    pub greedy: bool,
    pub busy: Option<Operation>,
    pub refreshing: bool,
    pub update_status: String,
    pub theme_mode: iced::theme::Mode,
    pub hovered_package: Option<PackageKey>,
    pub selected_packages: HashSet<PackageKey>,
    pub active_upgrade: HashSet<PackageKey>,
    pub active_upgrade_tasks: HashMap<u64, HashSet<PackageKey>>,
    pub next_upgrade_job_id: u64,
    pub upgrade_queue: VecDeque<UpgradeJob>,
}

impl State {
    pub fn outdated(&self) -> &OutdatedLists {
        if self.greedy {
            &self.outdated_cache.greedy
        } else {
            &self.outdated_cache.normal
        }
    }

    pub fn is_busy(&self) -> bool {
        self.busy.is_some() || self.refreshing || !self.active_upgrade_tasks.is_empty()
    }

    pub fn refresh_active_upgrade(&mut self) {
        self.active_upgrade = self
            .active_upgrade_tasks
            .values()
            .flatten()
            .cloned()
            .collect();
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    SearchChanged(String),
    OutdatedToggled(bool),
    GreedyToggled(bool),
    UpdateRequested,
    UpdateFinished(String, OutdatedCache),
    UpgradeRequested,
    UpgradeFinished(u64, String, Vec<PackageKey>, Vec<PackageKey>),
    RefreshFinished(String, PackageSnapshot),
    RowUpgradeRequested(PackageKey),
    UninstallRequested,
    UninstallFinished(String, Vec<PackageKey>, PackageSnapshot),
    ThemeChanged(iced::theme::Mode),
    PackageHovered(PackageKey, bool),
    PackageSelected(PackageKey, bool),
}
