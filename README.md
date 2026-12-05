# BrewDesk

A desktop application built with Rust and Iced for viewing and managing packages installed by Homebrew on your machine (Formulae and Casks).

## Features

- On startup, reads the output of `brew list --formula --versions` and `brew list --cask --versions`, displaying each package name on the left and its installed version right-aligned in two separate columns; when an update is available, the new version from `brew outdated --json` is appended, e.g. `xz 5.8.4 < 5.8.5` or `freecad 1.1.4 != 26.3`
- Filters Formulae and Casks by name in real time as you type in the search box (case-insensitive, version text is not searched), with the displayed counts updated accordingly
- The **Outdated only** checkbox narrows both lists to packages reported by `brew outdated --json`; it can be combined with the name filter
- The **--greedy** checkbox switches to the `brew outdated --greedy --json` results, including casks with `:latest` or auto-updates that would otherwise be skipped; it is only available while **Outdated only** is checked, and is reset to off when that checkbox is cleared. Both modes are cached at startup, so toggling is instant and no command is run
- With one or more packages selected, the **Upgrade** button becomes clickable and runs `brew upgrade` for the selected formulae and `brew upgrade --cask` for the selected casks on a background thread (adding `--greedy` for casks when that option is on); it stays clickable while another upgrade runs and starts the new batch concurrently; a spinner replaces the checkbox on each upgrading row until its batch finishes, then the package lists and both cached outdated lists are refreshed once all upgrade batches finish
- Right-clicking a package row opens an `iced_aw` context menu at the pointer with an **Upgrade** action that upgrades only that Formula/Cask; clicking outside or pressing Esc closes it
- Clicking the **Update** button runs `brew update` on a background thread; further clicks are ignored while the update runs, and the result is reported in the status bar. Outdated data is refreshed afterwards
- Follows the system light/dark theme, including live theme changes

## Screenshots

![screenshot.png](screenshots/screenshot.png)

## Requirements

- macOS or Linux with [Homebrew](https://brew.sh/) installed
- A Rust toolchain (the project uses Rust 2024 edition; the latest stable version is recommended)
- Graphics/windowing dependencies required by Iced (on Linux, typically wayland/X11 development libraries; see the [Iced documentation](https://github.com/iced-rs/iced))

## Build and Run

```bash
# Build and run
cargo run

# Build only (binary at target/debug/BrewDesk)
cargo build

# Release build
cargo build --release
```

## Usage

1. Make sure `brew` is available in your `PATH`; otherwise the app starts with empty lists and prints the reason to standard error.
2. The window opens at 900×620 by default. Formulae are shown on the left and Casks on the right; the number in each heading is the count of currently displayed items.
3. Type into the **Filter by name...** field to filter both lists.
4. Check **Outdated only** to show only formulae and casks that have an updated version available; this works together with the name filter.
5. While **Outdated only** is checked, **--greedy** becomes clickable and switches to the cached `brew outdated --greedy --json` results, which also report casks with `:latest` or auto-updates; no command is run when toggling. Clearing **Outdated only** disables and resets **--greedy**.
6. Select package rows with their checkboxes; **Upgrade** and **Uninstall** become clickable. **Upgrade** runs `brew upgrade` for the chosen formulae and casks; each upgrading row shows a spinner in place of its checkbox until it finishes. You can select more packages and click **Upgrade** again while it is running; the new batch starts immediately and runs concurrently with the existing one. **Update** and **Uninstall** stay disabled until all upgrade batches and the final refresh finish.
7. Right-click any row to open the context menu at the pointer and upgrade just that Formula/Cask without changing the checkbox selections; click outside or press Esc to dismiss it.
8. Click **Update** in the top-right corner to run `brew update`. The status bar shows `Updating Homebrew...` while it runs and displays the success or failure message when finished, then refreshes both cached outdated lists.

## Project Structure

```
.
├── Cargo.toml      # Package metadata and dependencies (iced, iced_aw, serde, serde_json)
├── src/main.rs     # All app logic and UI (Iced Elm-style architecture)
└── README.md
```
