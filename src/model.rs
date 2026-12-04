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
}

pub type PackageKey = (PackageKind, String);

#[derive(Clone, Debug)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub kind: PackageKind,
}

#[derive(Deserialize)]
struct OutdatedEntry {
    name: String,
}

#[derive(Deserialize)]
struct OutdatedReport {
    formulae: Vec<OutdatedEntry>,
    casks: Vec<OutdatedEntry>,
}

pub fn parse_outdated(bytes: &[u8]) -> Result<(Vec<String>, Vec<String>), serde_json::Error> {
    let report: OutdatedReport = serde_json::from_slice(bytes)?;
    Ok((
        report.formulae.into_iter().map(|entry| entry.name).collect(),
        report.casks.into_iter().map(|entry| entry.name).collect(),
    ))
}

#[derive(Clone, Debug, Default)]
pub struct PackageSnapshot {
    pub formulae: Vec<Package>,
    pub casks: Vec<Package>,
    pub outdated_formulae: Vec<String>,
    pub outdated_casks: Vec<String>,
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
    pub outdated_formulae: Vec<String>,
    pub outdated_casks: Vec<String>,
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
    UpdateFinished(String, Vec<String>, Vec<String>),
    UninstallRequested,
    UninstallFinished(String, Vec<PackageKey>, PackageSnapshot),
    ThemeChanged(iced::theme::Mode),
    PackageHovered(PackageKey, bool),
    PackageSelected(PackageKey, bool),
}
