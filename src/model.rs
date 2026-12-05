use serde::Deserialize;
use std::collections::HashSet;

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
pub struct PackageSnapshot {
    pub formulae: Vec<Package>,
    pub casks: Vec<Package>,
    pub outdated_formulae: Vec<OutdatedEntry>,
    pub outdated_casks: Vec<OutdatedEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Update,
    Uninstall,
}

#[derive(Default)]
pub struct State {
    pub all_formulae: Vec<Package>,
    pub all_casks: Vec<Package>,
    pub outdated_formulae: Vec<OutdatedEntry>,
    pub outdated_casks: Vec<OutdatedEntry>,
    pub search_text: String,
    pub outdated_only: bool,
    pub busy: Option<Operation>,
    pub update_status: String,
    pub theme_mode: iced::theme::Mode,
    pub hovered_package: Option<PackageKey>,
    pub selected_packages: HashSet<PackageKey>,
}

#[derive(Clone, Debug)]
pub enum Message {
    SearchChanged(String),
    OutdatedToggled(bool),
    UpdateRequested,
    UpdateFinished(String, Vec<OutdatedEntry>, Vec<OutdatedEntry>),
    UninstallRequested,
    UninstallFinished(String, Vec<PackageKey>, PackageSnapshot),
    ThemeChanged(iced::theme::Mode),
    PackageHovered(PackageKey, bool),
    PackageSelected(PackageKey, bool),
}
