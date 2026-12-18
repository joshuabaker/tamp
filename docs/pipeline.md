# How Tamp compresses a video

Each video goes through these steps. The queue runs one video at a time.

1. **Probe** with ffprobe: resolution, frame rate (variable frame rate keeps its original timestamps), SDR, HLG or Dolby Vision, audio codec and metadata.
2. **Quality search.** Encode 3–5 short samples spread across the video and run an interpolated binary search on x265's CRF until the samples reach the target VMAF.
   - The encoder is software x265 at the Encoder speed setting's preset (fast by default), Main10, `aq-mode=3`, and `tune=grain` only for noisy sources. No hardware encoders.
   - The target is a low VMAF percentile (around the 5th), not the mean, so the worst moments still look right.
   - 4K sources are scored with the 4K VMAF model.
   - HDR sources are tone-mapped to SDR the same way, original and encode alike, before scoring.
3. **Skip check.** If the predicted saving is below the "Skip small savings" setting (a percentage, or with Custom a percentage and a size in MB, either of which can skip it), the video is marked Skipped and not encoded. The search stops early once that's certain: a higher CRF never makes a bigger file, so if even the lowest-CRF attempt that missed the target saves too little, no later attempt can, and the video is skipped without finishing the search.
4. **Full encode**, following the Apple playback rules below.
5. **Verify.** The whole output is scored with VMAF. If it isn't smaller than the original, it's deleted and the video is marked Skipped ("no saving").
6. **Dolby Vision.** For profile 8 (iPhones record 8.4), each frame's Dolby Vision metadata is carried through the encode, and the file keeps its Dolby Vision configuration record. Tamp checks the result; if Dolby Vision didn't survive, it's removed and the video is saved as plain HLG (or HDR10), and its details say why. Other profiles are saved as their base layer, with a note.

## Apple playback rules

So that QuickTime, iPhone, iPad and Apple TV play every output:

- Tagged `hvc1`, with a Dolby Vision configuration record when Dolby Vision is kept, as iPhones save it.
- x265's `--level-idc` is set, with matching VBV limits.
- Muxed with `+faststart` into the same container type as the source (`.mp4` or `.mov`).
- Audio is copied, and converted to AAC only when Apple devices can't play it.
- Creation date, location and rotation metadata are kept.
- Never trimmed, and the frame rate and timestamps never change.

## Outputs

- By default the new file is saved next to the original as `name.tamp.ext`, or wherever the Custom path pattern says.
- "Replace the original" moves the original to the Trash, but only after the new file has been verified.
- Nothing is ever overwritten without verifying first.
