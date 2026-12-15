# Playback test checklist

Manual checks for Tamp's output on Apple devices. Run the full checklist before each distributed build, and run the affected sections whenever encoding, muxing, tagging or metadata handling changes.

For each run, record the Tamp commit, the date, and the macOS, iOS and tvOS versions used.

## Sample set

Use one source clip of each kind, from the same set the pipeline tests use where possible:

| ID | Source | Container |
| --- | --- | --- |
| S1 | SDR 1080p30, H.264 | .mp4 |
| S2 | SDR 4K60, H.264 | .mov |
| S3 | iPhone HLG 4K30 | .mov |
| S4 | iPhone Dolby Vision (Profile 8.4) 4K60 | .mov |
| S5 | Variable frame rate (iPhone slow-motion or screen recording) | .mov |
| S6 | Portrait video (rotation metadata) | .mov |
| S7 | Non-Apple audio codec (such as Opus or AC-3 in .mp4) | .mp4 |
| S8 | .m4v source | .m4v |

## For every output

- [ ] It's named `name.hevc.ext` next to the original, in the same container type as the source.
- [ ] ffprobe shows the codec tag `hvc1` for every output, and for S4 also a "DOVI configuration record" (profile 8, compatibility 4).
- [ ] The `moov` atom is at the start of the file (faststart), so playback starts at once over the network or from iCloud.
- [ ] Duration and frame count match the source, with no trimming.
- [ ] The frame rate and timestamps match the source. S5 stays variable frame rate.
- [ ] Audio streams match the source. Only S7's audio was converted to AAC.
- [ ] Creation date, location and rotation metadata match the source.

## Mac (QuickTime Player and Finder)

- [ ] Opens and plays in QuickTime Player without a "convert" prompt.
- [ ] Finder shows a correct thumbnail, and Quick Look plays the file.
- [ ] Scrubbing is smooth, and seeking to the end works.
- [ ] S3 plays as HDR (EDR brightness) on an HDR display.
- [ ] S4 shows Dolby Vision in QuickTime's Movie Inspector (⌘I).
- [ ] S6 plays upright.
- [ ] Photos imports the file with the original date and location.

## iPhone

Transfer by AirDrop, and separately through iCloud Photos.

- [ ] Plays in Photos and in Files.
- [ ] S3 shows the HDR badge and plays as HDR.
- [ ] S4 shows the Dolby Vision badge and plays as Dolby Vision.
- [ ] S5 plays with the correct timing (slow-motion ramps are kept where the source had them).
- [ ] S6 plays upright.
- [ ] Photos shows the original date and location in the info panel.
- [ ] Editing in Photos (trim, filter) works and saves.

## Apple TV

Play through the Photos app (iCloud Photos), and separately through AirPlay from a Mac or iPhone.

- [ ] Plays without stuttering or dropped frames, including S2 and S4 at 4K60.
- [ ] S3 plays as HDR on an HDR TV.
- [ ] S4 plays as Dolby Vision on a Dolby Vision TV (check the TV's info overlay).
- [ ] Audio plays and stays in sync to the end.

## Fallbacks

- [ ] For a Dolby Vision source where the Dolby Vision step was forced to fail, the output is plain HLG, plays as HDR on every device above, and the item's details explain the fallback.
- [ ] For a "Replace original" run, the original is in the Trash only after verification, and the new file keeps the original's name and metadata.
