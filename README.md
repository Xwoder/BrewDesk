# BrewDesk

A desktop application built with Rust and Slint for viewing and managing packages installed by Homebrew on your machine (Formulae and Casks).

## Features

- On startup, reads the output of `brew list --formula --versions` and `brew list --cask --versions`, displaying each package name on the left and its installed version right-aligned in two separate columns
- Filters Formulae and Casks by name in real time as you type in the search box (case-insensitive, version text is not searched), with the displayed counts updated accordingly
- The **Outdated only** checkbox narrows both lists to packages reported by `brew outdated --json`; it can be combined with the name filter
- Clicking the **Update** button runs `brew update` on a background thread; the button is disabled while the update runs, and the result is reported in the status bar. Outdated data is refreshed afterwards

## Requirements

- macOS or Linux with [Homebrew](https://brew.sh/) installed
- A Rust toolchain (the project uses Rust 2024 edition; the latest stable version is recommended)
- Native backend dependencies for Slint (on Linux, typically Qt or wayland/X11 development libraries; see the [Slint documentation](https://slint.dev/docs/rust/))

## Build and Run

```bash
# Build and run
cargo run

# Build only (binary at target/debug/BrewDesk)
cargo build

# Release build
cargo build --release
```

The build script `build.rs` compiles `ui/app.slint` via `slint-build` at build time, so after editing the UI file simply run `cargo build` again to apply the changes.

## Usage

1. Make sure `brew` is available in your `PATH`; otherwise the app starts with empty lists and prints the reason to standard error.
2. The window opens at 900×620 by default. Formulae are shown on the left and Casks on the right; the number in each heading is the count of currently displayed items.
3. Type into the **Filter by name...** field to filter both lists.
4. Check **Outdated only** to show only formulae and casks that have an updated version available; this works together with the name filter.
5. Click **Update** in the top-right corner to run `brew update`. The status bar shows `Updating Homebrew...` while it runs and displays the success or failure message when finished, then refreshes the outdated data.

## Project Structure

```
.
├── Cargo.toml      # Package metadata and dependencies (slint, slint-build)
├── build.rs        # Compiles the Slint UI at build time
├── src/main.rs     # App logic: brew commands, list filtering, update status
└── ui/app.slint    # Slint UI definition
```
