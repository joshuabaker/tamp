# Changelog

Each release's notes are taken from its section here. Versions follow
[semver](https://semver.org); the build number in brackets, such as
1.0.0 (42), counts every commit and only ever goes up.

## Unreleased

- New files are named `name.tamp.ext` instead of `name.hevc.ext`. Folders added to Tamp still skip files Tamp 0.1.0 made.
- The app icon has macOS 26's corner shape.
- Right-click a finished video to open or show the compressed file or the original.
- New files appear in an open Finder window straight away.
- The queue is a compact table: one row per video, finished ones on top, a Queued group below, as much status text as fits beside each name, long names shortened in the middle as in Finder, and an actions button on every row.
- Settings dropdowns use native macOS menus, with each option's description under its name.
- Finished videos show their new file. Drag a thumbnail out of Tamp to drag the file, as from Finder.
- Quality defaults to Balanced (VMAF 91), which makes much smaller files. Settings you've already saved are kept.
- New Encoder speed setting, from Ultrafast to Placebo, defaulting to Fast: slower makes smaller files and takes longer.
- Progress no longer sits at 100% while Tamp checks the new file.
- Skip small savings has a Custom option: skip below your own percentage and size in MB, fractions allowed.

## 0.1.0

The first release.

- Compresses videos to HEVC at the smallest size that still looks the same, measured with VMAF, and only keeps files it has checked in full.
- Keeps iPhone Dolby Vision, HLG and HDR10, audio, creation date, location and orientation, and plays in QuickTime and on iPhone, iPad and Apple TV.
- Add videos and folders by dropping them on the window or the Dock icon, or with Add Videos….
- Skips videos that wouldn't save much, and can save next to the original, replace it (the original goes to the Trash once the new file is checked) or save to a custom location.
- Updates itself.
- Encodes with x265's slow preset rather than veryslow: several times faster, with files no bigger at the same quality.
- Decides sooner when a video isn't worth compressing, so folders of already-efficient videos go faster.
- Select several videos as in Finder (Shift-click, ⌘-click, ⌘A, Shift-arrows) to open, cancel, retry or remove them together.
- Remove videos with Delete, including one that's compressing (Tamp asks first). Clean up is ⌘⇧⌫.
