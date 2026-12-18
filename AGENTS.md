# Tamp: agent instructions

Tamp is a macOS app that re-encodes videos to HEVC at the smallest file size that still meets a target VMAF score. How the pipeline works is in [docs/pipeline.md](docs/pipeline.md) and the approved UI is in [docs/design.md](docs/design.md). Read them before you change pipeline behaviour or UI.

This file is the single source of instructions for coding agents. `CLAUDE.md` only imports it, so put new instructions here and nowhere else.

## Stack

- **App shell:** Tauri v2. Bundle identifier `com.joshuabaker.tamp`. macOS only.
- **Front end:** TypeScript and React, built with Vite. Code lives in `src/`.
- **State:** Zustand.
- **Pipeline:** Rust, in `src-tauri/`. Probe, quality search, skip check, encode, verify and Dolby Vision handling are a Rust module, not front-end code.
- **Sidecars:** ffmpeg and ffprobe, one static GPL build with libx265 (10-bit), libvmaf and libzimg, made from pinned official sources by `scripts/build-ffmpeg.sh` for Apple Silicon and macOS 13+. They link only to macOS's own libraries, and the same build is used for development, tests and releases. Later, Av1an. They're bundled through Tauri's `externalBin` from `src-tauri/binaries/` (gitignored). Always call the bundled sidecars, never whatever is on `PATH`, and never Homebrew's ffmpeg. When you change a pinned version, update THIRD_PARTY_NOTICES.
- **Native macOS:** the open panel, Trash, package detection and the Settings dropdowns' pop-up menus (with each option's description as the item's subtitle) use `objc2`/`objc2-app-kit` (`src-tauri/src/macos.rs`). Notifications use Apple's UserNotifications framework (`src-tauri/src/notify.rs`, via `objc2-user-notifications`): Tamp reads the permission without asking (at launch and when a window is focused); "Notify when done" defaults on only when it's allowed; switching it on shows the system prompt if Tamp hasn't asked yet, and declining turns it back off. It and shows banners while Tamp is in front. `tauri-plugin-notification` is only the fallback outside an app bundle (`tauri dev`), where the framework crashes.
- **Drag out:** dragging a row's thumbnail out of the window drags its file (the new one once done, otherwise the original), through `tauri-plugin-drag` (`src/dragOut.ts`).
- **Package manager:** pnpm. Don't add npm, yarn or bun lockfiles.
- **Lint and format:** Biome for TypeScript, rustfmt and clippy for Rust.
- **Tests:** Vitest with React Testing Library for the front end, and `cargo test` for the pipeline.

Ask the maintainer before adding a dependency, library or tool that this file doesn't already cover.

## Commands

```bash
pnpm install              # install front-end dependencies
scripts/setup-sidecars.sh # build ffmpeg once (several minutes), then copy it into src-tauri/binaries
pnpm tauri dev            # run the app in development
pnpm tauri build          # local release build (never publish it, see below)
scripts/make-dmg.sh src-tauri/target/release/bundle/macos/Tamp.app out/Tamp.dmg  # its disk image
pnpm test                 # front-end tests (Vitest)
pnpm lint                 # Biome lint and format check (code files only, not Markdown)
pnpm format               # Biome check --write: apply formatting and safe fixes
pnpm typecheck            # tsc --noEmit
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo fmt --manifest-path src-tauri/Cargo.toml
```

Before you call a change done, run the lint, typecheck and test commands for each side you touched.

## Testing

- Pipeline tests (`src-tauri/tests/pipeline.rs`) generate short clips with ffmpeg covering SDR, HLG (with audio), 4K60, variable frame rate and iPhone Dolby Vision (profile 8.4). The Dolby Vision clip's metadata is made with dovi_tool, a test-only tool that isn't bundled: install it with `cargo install --locked --git https://github.com/quietvoid/dovi_tool.git --tag 2.3.4 --root src-tauri/target/dovi_tool dovi_tool`, or set `TAMP_DOVI_TOOL`. `TAMP_DV_FIXTURE` points the test at a real iPhone clip instead; CI uses FFmpeg's test sample `https://fate-suite.ffmpeg.org/hevc/dv84.mov` (1080p, profile 8.4, rotated). With dovi_tool available, the test checks every frame's Dolby Vision metadata comes through byte for byte.
- Queue flow tests (`flow_tests` in `src-tauri/src/queue.rs`) run the real queue on Tauri's mock runtime with stand-in ffmpeg and ffprobe scripts: start, pause, resume, cancel, re-add, remove and Start automatically, checking the main button never shows Pause over a stuck queue. Add one whenever you change how the queue starts, stops or picks the next video.
- Tests that need the sidecars or the clips skip with a clear message when those are missing, so that `cargo test` stays usable without them.
- Keep the fast unit tests (CRF interpolation, percentile maths, skip check, output naming, folder-scan filters) free of ffmpeg so they run in milliseconds.
- Manual playback checks on a Mac, an iPhone and an Apple TV are in [docs/playback-tests.md](docs/playback-tests.md). Update that checklist whenever muxing, tagging or metadata handling changes.

## Pipeline rules that must not regress

- Software x265 only, at the preset the Encoder speed setting picks (fast by default; the search hits the same VMAF whatever the preset, so slower presets only make smaller files, and past slow barely: veryslow took about 6× as long as slow for files no smaller), Main10, `aq-mode=3`, and `tune=grain` only for noisy sources. Never use hardware encoders.
- The quality search targets a low VMAF percentile (around the 5th), not the mean. Use the 4K VMAF model for 4K sources. For HDR, tone-map both the reference and the encode to SDR the same way before scoring.
- Apple playback:
  - Tag `hvc1`, also when Dolby Vision is kept: like an iPhone, profile 8 keeps its Dolby Vision configuration record (dvcC/dvvC) beside an `hvc1` sample entry. ffmpeg carries each frame's Dolby Vision metadata through the encode (`-dolbyvision 1`); `scripts/ffmpeg-patches/` lets the `.mov` muxer write the record.
  - Set `--level-idc` with matching VBV limits.
  - Mux with `+faststart` into the same container type as the source.
  - Copy audio unless Apple devices can't play it, and convert to AAC only then.
  - Keep creation date, location and rotation metadata.
  - Never trim, and never change the frame rate or timestamps (variable frame rate stays variable).
- If `name.tamp.ext` already exists next to the original, skip the video (Skipped, "output exists") as soon as it is added and again before it starts; never write a numbered copy. The only exception is Redo, whose new file replaces its own earlier output after verifying, with the earlier one moved to the Trash.
- Outputs are written as `name.tamp.ext` next to the original by default, or wherever the Custom path pattern says (`{path}`, `{filename}`, `{ext}`; expanded in `encode::expand_pattern`). The in-progress file is written beside its destination. Never overwrite or trash an original until the new file has been verified (full VMAF pass and smaller than the original). If the output isn't smaller, delete it and mark the item "Skipped" (the "no saving" reason; a predicted saving below the minimum is the other Skipped reason).
- Dolby Vision profile 8 (8.1, 8.2, 8.4) is kept; other profiles are saved as their base layer with a note. If the encode loses Dolby Vision, strip what's left, fall back to plain HLG (or HDR10) and record why in the item's details.

## UI conventions

- The approved UI design is [docs/design.md](docs/design.md), with exact tokens and component styles in `docs/design/tokens.css`. Build to it.
- Custom mono design in the bundled Allo font, in light and dark mode. Don't imitate native macOS controls or use the system accent colour.
- Settings has its own window (one per app, opened by ⌘, or the gear). "Include subfolders?", "Stop compressing?" and update notices are standard macOS alerts, shown as sheets on the main window (`macos::alert`). Tamp has no modals of its own.
- Greys and colours sit on 5% HSL steps unless docs/design.md lists an exception.
- `src/styles/tokens.css` is a copy of `docs/design/tokens.css` with only the font path changed. Keep them in step; Biome is set to skip both, and everything under `docs/`.
- There is one window, one queue and one set of settings (`src-tauri/src/queue.rs`). Settings apply app-wide and are saved for the next launch; a video already compressing or done keeps the settings it started with. There is no New Window (⌘N).
- Videos and folders can also be dropped on the Dock icon or opened with Tamp from Finder (`RunEvent::Opened` in `lib.rs`); they're added exactly like a drop on the window. The bundle declares mp4, mov, m4v and folders with rank Alternate (`bundle.fileAssociations`), so Tamp appears in Open With but never becomes the default app.
- The queue is a table: one 36px row per video, finished and compressing videos above a "Queued" divider and the waiting ones below (`displayOrder` in `src/format.ts`; selection and arrow keys follow it). Each row shows as much status text as fits after its name (long, short or none; `useStatusFit` in `QueueList.tsx`). Each row has an actions button that opens the same native menu as right-click.
- The queue is keyboard-driven too, and selects like Finder: click or ↑/↓ selects, Shift-click or Shift-↑/↓ extends, ⌘-click toggles, ⌘A (Edit > Select All, a custom menu item that selects text instead when Settings is in front) selects all. Double-click or Return opens in the default app, Delete or right-click > Remove removes (a compressing video only after a native "Stop compressing?" sheet, then it stops in the background), and the right-click menu acts on the whole selection, including Show Original/Compressed in Finder. When a new file is saved, Tamp tells Finder (`macos::note_changed`), because an open Finder window can miss the hidden in-progress file being renamed. Clean up is ⌘⇧⌫. There is no hover play button and no Quick Look.

## Installer disk image

- `scripts/make-dmg.sh` makes `Tamp.dmg`, not Tauri (`bundle.targets` is only `app`): Tauri's disk image detaches before Finder saves the window layout, so its background and icon positions are lost.
- The window is a fixed layout in `src-tauri/dmg/`: `background.tiff` (drawn by `scripts/dmg-background.sh` with ImageMagick, 1x and 2x) and `DS_Store` (Finder's saved layout: window size, 128pt icons and their positions, and the background). The icons' artwork and labels have the same margin on all four sides, and the arrow is centred between the artwork. Change the background and the layout together.
- The background is light on purpose: Finder draws a background picture over white and its icon labels in black, even in dark mode.

## App icon

- The master is `docs/design/app-icon-1024.png`: the artwork fitted to Apple's macOS icon shape (an 824px continuous-corner rounded square on a 1024 canvas, with a soft shadow). Regenerate the sizes with `pnpm tauri icon docs/design/app-icon-1024.png -o <tmp>` and copy only the macOS files (`32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.icns`, `icon.png`) into `src-tauri/icons/`.
- The icon is a trademark, like the name.

## Updates

- Tauri's updater (`tauri-plugin-updater`, `src-tauri/src/updates.rs`) checks `releases/latest/download/latest.json` on GitHub at launch and once a day while "Check for updates" is on, and from Tamp > Check for updates…. It downloads a new version quietly, then asks with a standard macOS alert sheet on the main window (`macos::alert`). Manual checks also answer "You're up to date" or a failure the same way. The front end isn't involved.
- Automatic checks only ask while the queue is idle, or once it finishes. Installing while videos are compressing waits for the queue to finish ("Install When Done").
- The updater's public key is in `tauri.conf.json` (`plugins.updater.pubkey`). The private key and its password are the maintainer's secrets, given to release builds as `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Never commit them or print them. Builds without the public key hide "Check for updates…" and never check.
- Release builds turn on `bundle.createUpdaterArtifacts`; local builds leave it off so they don't need the private key.

## Releases and versions

- Versions are semver (`1.2.3`) plus a build number in brackets, `1.2.3 (45)`: CFBundleShortVersionString and CFBundleVersion. The build number is the commit count, set by the release workflow, so it only goes up.
- To release: move CHANGELOG.md's Unreleased notes under a `## X.Y.Z` heading, run `scripts/release.sh X.Y.Z` (sets the version in package.json, tauri.conf.json and Cargo.toml, commits "🔖 Tamp X.Y.Z" and tags `vX.Y.Z`), then `git push origin main vX.Y.Z`. `.github/workflows/release.yml` builds, signs, notarises and publishes it.
- Every change people get is a release with a new version; there are no rebuilt "same version" releases, because the updater only offers higher versions. Bug fixes and small polish: patch (1.2.3 → 1.2.4). New features or visible behaviour changes: minor (1.2 → 1.3). Major only for a deliberate break, such as dropping a macOS version. When finishing a change, say which it would be.
- CI (`.github/workflows/ci.yml`) runs lint, typecheck and every test on an Apple Silicon macOS 15 runner, on each push to main and each pull request that touches more than Markdown and `docs/`. It never uploads builds. The release workflow runs the same suite on the tagged commit first and only builds if it passes, so every published build has passed CI. macOS minutes count ten times against a private repo's free allowance, so keep CI to one runner and don't push needlessly; once the repo is public, Actions is free.
- Release secrets (repository secrets, never committed): `APPLE_CERTIFICATE` (base64 Developer ID Application .p12), `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_API_ISSUER`, `APPLE_API_KEY`, `APPLE_API_KEY_P8` (App Store Connect key, for notarising), `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

## Code conventions

- TypeScript in strict mode. Don't use `any` without a comment explaining why.
- Keep the Tauri command and event types between Rust and TypeScript in one place on each side, and keep the two in sync.
- Rust errors use typed error enums. People only ever see `Error::user_message()`: one short plain sentence, with no paths, codes or tool output. Common problems (incomplete or damaged file, no video, no permission, disk full, file missing, unusable save location) get their own sentence; anything else gets a generic one. The full detail (`Display`) goes to `failures.log` in the app's log folder (`~/Library/Logs/com.joshuabaker.tamp/`).
- Long-running pipeline work runs off the main thread and reports progress through Tauri events. The queue runs one file at a time.

## Licensing and distribution

- Tamp is GPL-3.0 (see `LICENSE.md`). Every dependency and bundled binary must be compatible with GPL-3.0.
- "Tamp" and its icon are trademarks, and forks must use a different name and icon.
- **Builds are published only as signed, notarised GitHub Releases** of this repository, made by the release process. Each release carries one disk image, `Tamp.dmg`, with the same name every time so the Gumroad product and the website can link to `releases/latest/download/Tamp.dmg`, the updater files (`latest.json`, the update archive and its signature) and `tamp-ffmpeg-source-X.Y.Z.tar.xz`, the GPL source of the bundled ffmpeg. The app includes `licenses/dependencies.txt`, generated by `scripts/dependency-licences.py`. Don't upload builds anywhere else, and don't attach binaries to CI runs that aren't releases. Gumroad (pay what you want, from $0) stays the front door, via the website.
- Keep `THIRD_PARTY_NOTICES` current. When you add, update or remove a bundled program or a library with notice requirements, update its licence and source link there.
- Don't set up a CLA, `CONTRIBUTING` file or any other contribution policy without asking the maintainer first.
