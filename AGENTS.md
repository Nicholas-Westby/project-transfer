# Project Transfer

Rust desktop app (egui) that mirrors project folders between computers on a LAN.
What the app does and how to use it: `README.md`.
How to do local development: `DEVELOPMENT.md`.

## Constraints

- Never shell out for file transfer, discovery or networking. `std::fs`, tokio and the listed crates only. The only processes the app starts are a project's commands, the file manager that shows the log folder (`open`, `explorer`, `xdg-open`) and, to update itself, cargo building the installer and then the installer. Besides cargo, the installer runs only platform tools: `codesign`, `iconutil`, `ditto`, `plutil`, `lsregister`, `pgrep`, `pkill` and `open` (to reopen the app after an update) on macOS; PowerShell (for the Start menu shortcut), `tasklist` and `taskkill` on Windows; `kill` on Linux, which finds a running copy in `/proc`. With `--reopen`, it also starts again the app it closed.
- No shell scripts in the repo, apart from the `install` and `install.ps1` wrappers, which only check for a C compiler (`install`, off macOS), offer to install Rust when it's missing, and run `cargo xtask`, and `.githooks/pre-commit`, which only runs `cargo xtask`. Other tooling is Rust (`xtask`, run with `cargo xtask`).
- Every commit counts the patch version up and refreshes `words.txt` and `phrases.txt`: `.githooks/pre-commit` runs `cargo xtask pre-commit`. Turn it on once per clone with `cargo xtask hooks`. The app shows the version next to the settings cog.
- `words.txt` lists every word in the tracked text files, and `word-changes.txt` the words the latest word-changing commit added (`+`) or removed (`-`). `phrases.txt` and `phrase-changes.txt` do the same for words that mix cases, such as `ActivityKind` or `macOS` (not `TLS`), and for IP addresses such as `10.0.0.5` or `fe80::1`; `words.txt` lists the parts of mixed-case words, except for keys and other random-looking ones. All four are generated; never edit them by hand. Rules are in `xtask/src/words.rs`, `xtask/src/phrases.rs` and `xtask/src/addresses.rs`.
- Only private addresses: 10/8, 172.16/12, 192.168/16, 169.254/16, 127/8, ::1, fc00::/7, fe80::/10. Updates are the one exception: installed copies ask GitHub over HTTPS (`src/update`). Tests serve updates locally and never reach GitHub.
- Installed copies update by downloading `main`'s source, running `cargo build --package xtask --target-dir target` in it and then `target/debug/xtask install --dest <their folder> --reopen`, not through cargo, so that the app it reopens doesn't inherit cargo's environment. Copies already installed do exactly that, so keep both commands and the top `Cargo.toml`'s `[package]` version working. Only builds by the installer look for updates: `build_release` sets `PROJECT_TRANSFER_INSTALLED`.
- mDNS service type: `_projtransfer._tcp.local.`
- A remote command (`src/remote_commands.rs`) runs here for the paired computers its user ticked, whatever they may push or pull. It stays on this computer, also once no computer is ticked or paired, until its user lets it travel again (`Action::LetCommandTravel`), and deleting it sends none of its text. Nothing a peer sends changes it, who may run it or the folder it runs in; what runs is the text its user saved, by its hash. A peer chooses only which offered command and the values of its inputs, each of which the computer that runs the command holds to the type its user gave that input (`src/input_types`), from its own copy and before anything starts; what an asking computer or the control API checks first is a courtesy. A peer that may push still changes the files in that folder, which the app says wherever its user ticks one or lets one push.
- The control API (`src/control`, `src/core/control.rs`, `src/core/control_routes.rs`) listens on 127.0.0.1 only, port 47821 unless taken, and answers only a request that names this computer in `Host`, has no `Origin` and, for anything but its help, carries the token from `control-api.json`. The token is new at each start, and the file is there only while the API answers. It runs nothing but remote commands paired computers offer this one. Its help (`src/control/help.md`, which `src/control/help.rs` fills in) is the same text the app's Help shows; keep it in step with the routes.
- Data home: `Project Transfer` in the per-user local app data folder (`store::default_root`; `~/.local/share` on Linux), overridden by env `PROJECT_TRANSFER_HOME`. One copy of the app runs per data home (`single_copy`).
- Files in the data home: `instance.json`, `peers.json`, `projects.json`, `shared-commands.json`, `baselines/<project id>.json`, `identity/cert.der`, `identity/key.der`, `logs/`, `instance.lock`, `show-window`, `update.json` (an update under way) and `control-api.json` (the control API's address and token while it answers, readable by its user only). All JSON writes are temp-file-then-rename.
- The window's app id, and so its X11 window class, is `project-transfer`. The Linux launcher (`project-transfer.desktop`, `StartupWMClass`) and icon go by the same name; change them together.
- `Os` values travel in scans and commands, so a new one needs a new `PROTOCOL_VERSION`.
- When a change alters what the main window looks like, run `cargo xtask screenshot` and commit the updated `assets/images/project-transfer.webp`. It renders mock data only.
- Default theme is dark. Palette and type are set in `src/ui/theme.rs`.
- UI copy: sentence case, buttons name their action, errors say what happened and what to do. No ALL CAPS labels.
- Comments say why, not what (the exception being more subtle/complex areas).
- Commits: Conventional Commits, summary at most 80 chars, at most 3 bullets.
- Commit at the end of every task.
- Keep files under about 300 lines.

## Before calling anything done

Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`.
