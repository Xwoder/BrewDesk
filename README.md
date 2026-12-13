# BrewDesk

A Rust and Iced desktop manager for Homebrew formulae and casks. The interface follows the system appearance by default.

![BrewDesk showing sample packages in dark mode](screenshots/screenshot.png)

## Run

Use a recent Rust toolchain with edition 2024 support and make sure the desktop process can find `brew` on its PATH. On Linux, install the graphics and windowing libraries required by Iced.

```sh
cargo run
cargo build --release
```

## Manage installed packages

BrewDesk loads the inventory in the background, then checks for outdated packages. **Check for updates** runs `brew update` and reloads the inventory and version information. A failed check shows a retry option and leaves update status unknown.

- Click the icon beside **Check for updates** to cycle through Auto (monitor), Light (sun) and Dark (moon). Hover for the current mode and next action.
- Filter by name or category. Click a column heading to sort the displayed text, then click again to reverse the order.
- Click a row to load Homebrew information. Right-click an outdated package to upgrade it.
- The header checkbox selects or deselects visible rows. Selections persist across searches and categories. The footer counts hidden selections.
- **Upgrade selected** includes only selected packages reported as outdated. **Upgrade all** includes outdated packages across all categories, regardless of the current filter.
- **Uninstall** lists the full selection for confirmation. Check the package names and types before proceeding.

## Discover and monitor

**Discover** searches Homebrew formulae and casks by name. Click a result for details or choose **Install** and confirm.

**Activity** shows queued and running operations, duration and command output after completion, and retry controls for failures. Formulae and casks run in separate batches. Up to two upgrade batches run concurrently. Uninstall batches run sequentially. History and settings last for the current session.

## Settings

- Under **Appearance**, choose **Light**, **Dark**, or **Auto (follow system)**. Changes take effect immediately. Auto tracks system changes and is the default at startup.
- Enable `--greedy` to include auto-updating and latest casks in checks and cask upgrades.
- Enter an absolute Brewfile path to export to a new file or import with `brew bundle install --no-upgrade`. Only import trusted files because Brewfiles can execute code.
- **Disk usage** reports sizes of existing Cellar, Caskroom and cache directories with `du -sh`. Caskroom size may exclude applications installed elsewhere.
- **Preview cleanup** runs `brew cleanup --dry-run`. Review its output in Activity before confirming **Clean up**, which runs `brew cleanup`.

## Development

```sh
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
```

The application update loop and scheduler live in `src/main.rs`. State and filtering are in `src/model.rs`, Homebrew commands in `src/brew.rs`, and views in `src/ui.rs`.
