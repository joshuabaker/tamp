# How Tamp compresses a video

Each video goes through these steps. The queue runs one video at a time.

1. **Probe** with ffprobe: resolution, frame rate (variable frame rate keeps its original timestamps), SDR, HLG or Dolby Vision, audio codec and metadata.
2. **Quality search.** Encode 3–5 short samples spread across the video and run an interpolated binary search on x265's CRF until the samples reach the target VMAF.
   - The encoder is software x265: preset veryslow, Main10, `aq-mode=3`, and `tune=grain` only for noisy sources. No hardware encoders.
   - The target is a low VMAF percentile (around the 5th), not the mean, so the worst moments still look right.
   - 4K sources are scored with the 4K VMAF model.
   - HDR sources are tone-mapped to SDR the same way, original and encode alike, before scoring.
3. **Skip check.** If the predicted saving is below the "Skip small savings" setting, the video is marked Skipped and not encoded.
4. **Full encode**, following the Apple playback rules below.
5. **Verify.** The whole output is scored with VMAF. If it isn't smaller than the original, it's deleted and the video is marked Skipped ("no saving").
6. **Dolby Vision** (iPhone, profile 8.4): the metadata is extracted with dovi_tool, re-injected with the same frame count, and muxed with the Dolby Vision tags. If any of that fails, the video falls back to plain HLG and its details say why.

## Apple playback rules

So that QuickTime, iPhone, iPad and Apple TV play every output:

- Tagged `hvc1`, or `dvh1` when Dolby Vision is kept.
- x265's `--level-idc` is set, with matching VBV limits.
- Muxed with `+faststart` into the same container type as the source (`.mp4` or `.mov`).
- Audio is copied, and converted to AAC only when Apple devices can't play it.
- Creation date, location and rotation metadata are kept.
- Never trimmed, and the frame rate and timestamps never change.

## Outputs

- By default the new file is saved next to the original as `name.hevc.ext`, or wherever the Custom path pattern says.
- "Replace the original" moves the original to the Trash, but only after the new file has been verified.
- Nothing is ever overwritten without verifying first.
