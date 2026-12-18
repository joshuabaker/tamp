# Tamp UI design

This is the approved UI for Tamp, signed off on 15 December 2026. Where it and AGENTS.md disagree, this file wins.

Reference files, all in `docs/design/`:

- `tokens.css`: every colour, border, shadow and component style, exported from the mockup. Port these values exactly rather than eyeballing the screenshots.
- `fonts/AlloVariable.woff2` and `fonts/OFL.txt`: the UI font (SIL OFL 1.1, so it can be bundled. Add it to `THIRD_PARTY_NOTICES`).
- `mockup/*.dc.html`: the mockup boards as HTML, for reading markup and structure. They need the design canvas runtime to render, so treat them as source, not as a page to open.
- Live mockup (light row, dark row below it): https://claude.ai/artifact/Tec3tD731kyDfR6tZ8LMSW

## Decisions

- **Not native-looking any more.** A custom mono design in the Allo font. No `-apple-system`, no system accent colour, no native control imitation.
- **One list, no split view.** No detail pane and no per-video settings. Remove `DetailPane`, `VideoSettings` and the per-item overrides from the store and the Rust settings model.
- **Settings has its own window**, opened by ⌘, or the gear (changed 15 December 2026, after trying a full-window view, a modal and a sliding pane). There is only one Settings window.
- **Settings apply app-wide.** There is one main window and no New Window (⌘N). Changes are saved and used on the next launch. While videos are compressing, Settings shows a notice that changes only apply to videos still waiting.
- **"Include subfolders?" and update notices are native macOS alerts**, shown as sheets on the main window (changed 15 December 2026; the folder prompt was an in-window modal before). Tamp has no modals of its own.
- **"Kept original" is now "Skipped".** There are two skip reasons: the saving was too small, or there was no saving. They share the label and differ only in the tooltip text.
- The footer status shows only the total saved (for example "1.18 GB saved"), and only when there's a saving. Drop "5 of 7 done".

## Window

- Default size **480 × 600**, minimum size **420 × 420** (`minWidth`/`minHeight` in `tauri.conf.json`). Window corner radius 16px.
- Overlay title bar. Every empty area (title bar, footer gaps, the empty state) is a `data-tauri-drag-region`.
- Light and dark mode follow the system. Light mode is `.w` and dark mode is `.w.dark` in `tokens.css`.
- **Title bar:** 40px, centred "Tamp" in muted text. The native traffic lights are moved down and right (`trafficLightPosition` 16, 22) so they centre on the same line as the text, 20px from the top. In full screen the toolbar macOS would show is hidden, so the title stays visible.
- **Footer:** 56px with 12px side padding, laid out as a three-column grid (`1fr auto 1fr`):
  - left: gear icon button, then + icon button, 8px apart
  - centre: status text
  - right: a **Clean up** icon button (Phosphor `broom`, regular, same style as the gear), shown only when there are done, skipped, failed or cancelled videos, then the main action: **Start** (primary; hidden when nothing is waiting) becomes **Pause** (secondary) while running, and **Start** again while paused.
  - Footer buttons that appear or disappear (Clean up, Start/Pause) appear in two 150ms steps: the space opens (the buttons beside it slide over), then the button fades and scales from 95% in. They leave the other way round: fade and scale out, then the space closes. One that is fading out ignores clicks but looks unchanged. Start and Pause are one button that changes in place: both labels share a grid cell (so it is always as wide as the longer one), the shown label fades and scales between 95% and 100%, and the fill, border and text glide between primary and secondary, all over 300ms. Its hover still takes 150ms, like every other control. Clean up sits 8px from it, the same as the gear and +.
- **Bar edges:** each is a 1px line drawn *outside* the bar with `box-shadow`, so rows scroll under it and get shaded.
  - Light: bars match the window (#FFFFFF) and the line is 12% black.
  - Dark: bars are one step lighter than the content (#1A1A1A over #0D0D0D) and the line is 50% black. The footer also has a 1px inset top highlight of 5% white.
  - Outlined controls inside a bar take the bar's colour behind them (`--surf`), not the window's.

## Screens

### Empty state
A 96px square drop zone in the centre with a down arrow. No text. The dashed outline is an SVG `rect`, not a CSS `border: dashed`:
- 1.5px stroke, 15.25px corner radius, round caps
- `pathLength="400"`, `stroke-dasharray="2.84 7.16"`, `stroke-dashoffset="1.42"`

That gives 40 even dashes, 10 per side. Start is hidden.

The dashes use the controls' border top colour (`--b1`). On hover, or while files are dragged over the window, they step to the control hover colour (`--bh1`), the dashes march around the outline (one dash every 0.8s, pausing where they are when the pointer leaves), and the arrow goes from `--faint` to `--text`, all over 150ms.

### Queue
A single list in natural order, starting at the very top with no gap under the title bar. Drag to reorder (no handles). Scrollbars, here and everywhere, follow the macOS "Show scroll bars" setting.

**Row:** padding 10px 12px with a 12px gap; the hover background runs edge to edge using `--sel`.

- **Thumbnail:** 40 × 40, radius 8, video frame with `object-fit: cover`, 1px shadow (`--bsh`). It has an edge overlay (pseudo-elements with `z-index: 1`, which must sit above the `<img>`):
  - Light: a 1px border fading from 15% to 20% black, plus a 1px gloss 1px inside it, fading from 20% white to clear.
  - Dark: one 1px inside edge fading from 15% to 5% white, and no gloss.
- **Selecting** works as in Finder (added 16 December 2026): click selects one row; Shift-click selects the range from the last row clicked; ⌘-click adds or removes a row; ⌘A (Edit > Select All) selects every row; ↑/↓ move the selection and Shift-↑/↓ extend it. Selected rows use `--sel`. Dragging to reorder moves one waiting row. Dragging a done row drags its compressed file out of Tamp, as from Finder (to Finder, Messages, Mail, …); pressing a selected done row keeps the selection, so several can be dragged at once, and a click without a drag then selects just that row. Other rows can't be dragged out.
- **Opening:** double-click a row (or select rows and press Return) to open the videos in their default app. There is no play icon on hover (removed 15 December 2026).
- **Right-click a row:** a native menu with **Open**; **Show Original in Finder** and **Show Compressed in Finder** (each opens Finder with the file selected; a video that isn't done, or whose original was replaced, has just **Show in Finder**); **Try Again** (failed videos only); **Redo** (only for a done video whose settings have changed since it ran and whose original is still there: it runs again and the new file replaces the earlier one, which goes to the Trash); **Add to queue** (cancelled videos only); **Cancel** (waiting or compressing videos); then **Remove** (showing ⌫) and **Clean up**. Right-clicking a selected row when several are selected shows the same menu for all of them: each item appears if it suits any of them and acts on those it suits, and Remove reads **Remove N videos**. Right-clicking a row outside the selection selects only that row first. Delete (⌫ or ⌦) removes the selected videos the same way.
- **Removing a video that's compressing** first asks, in a standard macOS alert sheet: "Stop compressing “name”?", "It’s still compressing. Removing it stops it and deletes the unfinished file.", with **Stop and Remove** and **Cancel**. Stop and Remove takes it (and the rest of the selection) out of the list at once; ffmpeg is stopped and the unfinished file deleted in the background, and the queue moves on. Cancel leaves everything as it was.
- **Right-click the empty part of the list (or the empty window):** **Add videos…** (showing ⌘O), then **Clean up**. The + button's label is also "Add videos…", with "Add videos… ⌘O" as its tooltip, and the File menu item is "Add videos…" (⌘O).
- **Clean up** (footer broom button, File > Clean up, ⌘⇧⌫ like emptying the Trash; ⌘K until 16 December 2026) clears every Done, Skipped, Failed and Cancelled video from the list. It only appears when there is one.
- **Cancel** (waiting or compressing videos) marks the video Cancelled; a compressing one stops at once and the queue moves on. **Add to queue** (cancelled videos) puts it back at the bottom, as if just added.
- **Title:** 14/20, weight 500, one line with an ellipsis. **Never mute a file name**, whatever the status.
- **Line under the title:** 12/16, `--soft`. Title and line both use `text-box: trim-both cap alphabetic` with `padding-block: 5px; margin-block: -5px`, which keeps descenders and the ellipsis from clipping. They're 8px apart and centred against the thumbnail.
- **Order:** the queue always runs the first waiting video from the top. Only waiting videos can be reordered, and only among other waiting ones; retried and redone videos keep their place.
- **Status icon:** 18px, on the right. Its details popover appears straight away when hovering the icon, or after resting on any part of the row for 500ms. It opens centred above the pointer, or below it when there is no room above. Leaving the row, clicking, dragging or scrolling hides it.

**Status icons and the line under the title:**

| Status | Icon (18px SVG; full source in `mockup/Statuses.dc.html`) | Line under title | Tooltip |
|---|---|---|---|
| Waiting | dashed `--faint` ring: r7, 1.5px stroke, round caps, `stroke-dasharray 0.900 3.498` (10 even dashes) | Waiting | "Waiting" / "Should take about 48 minutes" |
| Checking quality | `--prog` ring with a pie inside showing progress | "40 minutes left" | "Checking quality · test 2 of 6" / "Finding the smallest size that still looks the same" |
| Encoding | same as above | "9 minutes left" | "Encoding 62%" / "About 9 minutes left" |
| Done | solid `--ok` circle, tick | "1.18 GB saved" | "Done · 51% smaller" with an Original / New / Saved table |
| Skipped | solid `--skip` circle, right arrow | Skipped | too small: "It would only save 6%, below your 10% minimum" (with no saving at all: "It wouldn't save any space, so it was left alone"); no saving: "The new file came out at 396 MB, no smaller than the 402 MB original, so the original was kept" |
| Cancelled | solid `--skip` circle with a cut-out minus (filled minus-circle) | Cancelled | "Cancelled" / "Right-click and choose Add to queue to compress it." |
| Failed | solid `--bad` circle, "!" | Failed | "Couldn't compress" / one plain sentence (no "Click to try again"; clicking the icon or right-click > Try Again retries). Never paths, codes or tool output: common problems have their own sentence (for example "This file isn't a complete video. It may still be copying, or it may be damaged."), anything else is "Something went wrong while compressing this video." |

- **Third Skipped reason:** if `name.tamp.ext` is already next to the original (with Save to set to Next to the original), the video is marked Skipped as soon as it is added, and checked again before it starts. Tooltip: "“Clip.tamp.mov” is already next to it, so this video was left alone".
- **Progress icon:** never less than 8% filled while compressing, so a video that has just started visibly has.
- **Progress icon (shape):** an outline ring (r7, 1.5px), plus an inner circle (r 2.5625, stroke-width 5.125) whose `stroke-dasharray` is `progress × 16.101`, rotated −90°.
- **Symbols on solid icons** (tick, arrow, "!") use `--icg`: white in light mode, #0D0D0D in dark mode, where they read as cut through to the window.

**Popovers** (dropdown menus and status tooltips) open centred on their control and always at least 8px inside the window, so their edges never meet the window border. They scale from 96% and fade in over 120ms, growing from the edge nearest their anchor, and play the same in reverse when they close.

**Tooltips (status popovers):**
- Background `--tip` (#1A1A1A light, #333333 dark), text `--tipt`, secondary labels `--tips`.
- Radius 8, padding 10px 12px, 12/16 text, width 200px, no border, shadow `--popsh`.
- Centred on the icon, 8px below it, and at least 8px inside the window. Known issue: below the first row this covers the icon two rows down. Flip it to open above the icon when there's room.

### Settings window
- Its own window, opening 64 points down and right of the main window's top-left, 600 × 690 by default and at least 420 × 420, always resized to fit its settings exactly (again whenever they change, such as when the compressing notice appears or goes; never taller than the screen), with the same 40px title bar as the main window reading "Tamp Settings". No in-window heading or close button.
- **Notice:** while any video is compressing, a full-width amber band sits above Quality, padded 16px, with no icon. "Videos are compressing" at the setting-label size, then at help-text size: "Changes apply to videos still waiting, not to ones being compressed or already done." Background, title and text share one amber hue, the text being the title with less contrast and chroma: light `oklch(97.5% 0.035 85)` background, `oklch(40% 0.08 60)` title, `oklch(52% 0.06 65)` text; dark `oklch(30% 0.05 65 / 0.5)`, `oklch(92% 0.06 85)`, `oklch(80% 0.045 80)`. No row line under it; in light mode a full-width 5% black line marks its bottom edge.
- **Rows:** 16px side margin, 16px vertical padding, separated by 1px lines at 5% (black light, white dark); the first row has no line above it. Label on the left (14/20, weight 500) with help text under it (12/16 `--soft`, 4px gap). Control on the right, 160px wide.
- **Footer:** **Reset to Defaults** (secondary), right-aligned after the rows with a 1px 5% line above. It flows as a sticky footer: at the bottom of the window when the rows are short, scrolling with them when they are long.

| Setting | Help text | Control | Default | Options |
|---|---|---|---|---|
| Quality | How closely the new file matches the original. | dropdown | Visually lossless | Smallest (VMAF 85), Balanced (91), Visually lossless (95; default), Archival (98), Custom ("Set your own VMAF target.") |
| Target VMAF (only shown when Quality is Custom) | Netflix's video quality score. [Read more](https://github.com/Netflix/vmaf) | number input | 95 | 70 to 99, step 1 |
| Skip small savings | Leave a video alone if compressing it would save less than this. | dropdown | Less than 10% | Less than 5%, 10%, 20%, 30%, Never skip |
| Save to | Where the new file goes. | dropdown | Next to the original | Next to the original ("Saved in the same folder, as filename.tamp.ext."), Replace the original ("The original moves to the Trash once the new file has been checked."), Custom ("Choose the folder and name with a path pattern.") |
| Path (only shown when Save to is Custom) | {path} is the original's folder, {filename} its name without the extension and {ext} its extension. After other folders, {path} nests inside them. | text field, full width under the label | `{path}/{filename}.tamp.{ext}` | Any path; relative paths start from the original's folder; missing folders are created. At the start, {path} is the full folder; after other folders it drops its leading slash or drive letter, so `/Out/{path}/{filename}.{ext}` saves `/Videos/Clip.mov` as `/Out/Videos/Clip.mov` on every system. Empty goes back to the default. |
| Subfolders | What happens to folders inside a folder you add. | dropdown | Ask each time | Ask each time ("Asks when a folder you add has folders inside it."), Always include ("Adds videos from every folder inside."), Top folder only ("Ignores the folders inside.") |
| Start automatically | Starts compressing as soon as videos are added. | toggle | on | When on, the Start button is hidden and videos start as they are added (Pause still shows while running). |
| Keep system awake | Stops the computer sleeping while videos are compressing. | toggle | on | |
| Notify when done | Sends a notification when every video is finished. When notifications for Tamp are denied, whatever the switch says: "Notifications for Tamp are turned off in System Settings. Turn on" (the link opens Tamp's page there). | toggle | on if macOS already allows notifications, otherwise off | Tamp reads the permission without asking. Switching it on when Tamp hasn't asked yet shows the native "Allow notifications" prompt; choosing Don't Allow turns it back off. When notifications are denied, the switch stays off and the help text links to System Settings. |
| Check for updates | Looks for a new version when Tamp opens and once a day. | toggle | on | Also Tamp > Check for updates…. |

Every dropdown option has a name (weight 500) and a short description line (12/16 `--soft`); the selected option shows a tick. The Quality descriptions are in `mockup/Settings.dc.html`, each ending with its VMAF target in brackets, for example "Fine on a TV (VMAF 91)." Visually lossless, the default, ends "(VMAF 95; default)". There is no divider before Custom. 

### Update alert (native)
Updates use the same native alert sheet. Tamp downloads a new version quietly first, then asks:
- **Ready:** "Tamp 1.2.0 is ready to install", "You have 1.1.0." and the release notes, with **Install and Relaunch** (or **Install When Done** while videos are compressing, which installs once the queue finishes) and **Later**. Found by the automatic check, it waits until the queue is idle.
- **Manual check only:** "You're up to date / Tamp 1.1.0 is the latest version." or "Couldn't check for updates", each with **OK**.

### Dock icon
Dropping videos or folders on Tamp's Dock icon, or choosing Open With > Tamp in Finder, brings the main window forward and adds them exactly like a drop on the window, including "Include subfolders?". Tamp is only ever an alternative app for videos, never the default.

### Include subfolders? (native alert)
- A standard macOS alert sheet on the main window (`macos::alert`). Esc cancels.
- While it shows, nothing else can be added: drops are ignored and File > Add videos… (⌘O) is disabled until it's answered.
- Title "Include subfolders?"; text "“Holidays” has folders inside it. Add the videos in those as well?"
- When several folders were dropped, the alert's checkbox reads "Apply to all 3 folders".
- Buttons: **Include Subfolders** (default), This Folder Only, Cancel.
- Ask before scanning. Never pre-scan a folder to decide whether to ask.

## Controls

Specs are in `tokens.css`. Every control's states are shown on the Controls board (`mockup/Controls.dc.html`).

- **Outlined controls:** buttons, icon buttons, dropdowns, number input, unticked checkbox, off toggle.
  - 1px border fading from 15% black at the top to 20% at the bottom, done with the `padding-box` / `border-box` background trick.
  - Shadow `--bsh`: 1px down, no blur, 2% black in light mode and 40% in dark.
  - Dark mode adds a flat 5% white fill (`--ctlfill`).
- **Hover:** the border darkens by 10% (15–20% to 25–30% black in light mode; 10% lighter in dark mode). No fill change and **no pressed state**. The primary button's hover steps its fill to #404040 (light) or #D9D9D9 (dark). Changed 15 December 2026 from a 5% step. Hovers fade over 150ms rather than snapping: buttons, icon buttons, dropdowns, the number input, toggles, checkboxes, queue rows and menu options. The gradient borders animate through registered `--bt`/`--bb` colour properties.
- **Primary button:** near-black fill with white text (inverted in dark mode), plus the same 1px shadow.
- **Disabled:** no fill, a `--div` border and `--faint` text.
- **Sizes:**
  - buttons: padding 7px 14px, radius 8, weight 500
  - icon buttons: 32 × 32, radius 8, 16px Phosphor regular icons (`gear`, `plus`)
- **Dropdown:**
  - Closed: shows the current value and a 12px chevron. An open dropdown looks the same as a closed one.
  - Menu:
    - opens 8px below the button, radius 8, 4px padding, with the same fading border and `--popsh` shadow
    - option highlight radius is 3px (8 − 1 border − 4 padding)
    - hovered or selected option uses `--sel`
- **Number input:**
  - Full control width, number left-aligned, tabular figures. Hide the native spinner.
  - Custom stepper: up and down chevrons matching the dropdown chevron, 8px apart and vertically centred as a pair. Each takes half the height as its hit area.
  - An arrow greys out at its limit. Values outside 70–99 snap to the limit.
  - Focus: a solid 40% border.
- **Checkbox:** 16px, radius 4. Ticked: `--text` fill with a 1.25px tick matching the Done icon's.
- **Toggle:**
  - 34 × 20 pill.
  - Off: window-colour track with the outlined border, and a grey knob (`--faint` light, #737373 dark).
  - On: `--text` track with a white knob (#0D0D0D knob in dark mode).
  - Knob 14px at 2px inset, sliding 14px.

## Type, colour, spacing

- **Font:** Allo (variable, bundled).
  - Text wraps with `text-wrap: pretty`; headings, setting labels and popover titles use `text-wrap: balance`.
  - Base 13/16.
  - File names and setting labels 14/20, weight 500.
  - Muted and help text 12/16.
  - Settings title 14/20, weight 500, like the setting labels.
  - Always antialiased.
- **Mono palette with three status colours,** set in OKLCH at one lightness and chroma per mode so they weigh the same: light `oklch(63% 0.19 h)`, dark `oklch(70% 0.17 h)`, with hue 150 (green), 262 (blue) and 27 (red). Skipped and Cancelled grey is `oklch(63% 0 0)` / `oklch(70% 0 0)`. The values below are the originals, replaced by these:
  - green `--ok` #19B359
  - blue `--prog` #3879FA (#6699FF in dark mode)
  - red `--bad` #E83030
- **Colour rule:** greys and colours sit on 5% HSL steps. Deliberate exceptions: the 2% light-mode control shadow, the 5% dark control fill, and the thumbnail edge stops.
- **Text colour:**
  - Light: text #1A1A1A on #FFFFFF.
  - Dark: text #FFFFFF on #0D0D0D. Consider #F2F2F2 for dark text to reduce glare; it hasn't been decided.
- **Highlighted row:** `--sel`, which is #F2F2F2 in light mode and #1A1A1A in dark.
- **Spacing:** multiples of 4px. Edges are 12px in the queue and bars, and 16px in Settings.

## Zoom (⌘+)

The layout must reflow, not just scale. At 150% the 420px window has 280 CSS px to work with:
- **Settings rows stack:** label and help text, then the control at full width. Toggle rows stay side by side.
- **Folder prompt buttons** stack vertically: Include Subfolders first, then This Folder Only, then Cancel.

See `mockup/SettingsZoom.dc.html`.

## Not done yet

- Show the title-bar line only once the list has scrolled, and the footer line only while there's more below.
- Flip the tooltip to open upwards so it doesn't cover the rows below.
- Dark mode, text colour: decide between keeping #FFFFFF and switching to #F2F2F2.

## Motion

Every transition and animation (hover fades, the drop zone's marching dashes, popovers, the folder prompt, the toggle knob) is turned off when the Mac has Reduce motion on.

## Windows opening

Both windows start hidden and appear once their page has painted (or after a second at most), and the page's first paint uses the theme background, so nothing flashes white in dark mode.
