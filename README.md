<h1>
  <img src="docs/design/app-icon-readme.png" width="32" height="32" alt="Tamp app icon" align="absmiddle">
  Tamp
</h1>

Tamp makes your videos smaller without making them look worse.

Drop in videos or folders and Tamp re-encodes each one to HEVC at the smallest size that still looks the same as the original. It measures how each result looks with [VMAF](https://github.com/Netflix/vmaf), Netflix's measure of visual quality, and only keeps a new file once it has checked the whole video and confirmed it's smaller. Videos that wouldn't save much are left alone.

The new files play in QuickTime and on iPhone, iPad and Apple TV, and keep their creation date, location and orientation. Tamp favours quality over speed, so it takes its time.

Tamp runs on Macs with Apple Silicon and macOS 13 or later.

## Licence and trademarks

Tamp is free software under the [GNU General Public License v3.0](LICENSE.md). Bundled programs and their licences are listed in [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES).

"Tamp" and the Tamp icon are trademarks of Joshua Baker. The licence covers the code, not the name or the icon, so a fork or modified version needs a different name and icon.
