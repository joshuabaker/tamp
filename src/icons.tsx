// Icons from the approved mockup: Phosphor (regular and fill) for controls,
// and the 18px status icons from docs/design/mockup/Statuses.dc.html.

import type { Item } from "./types";

export function GearIcon() {
  return (
    <svg aria-hidden="true" viewBox="0 0 256 256" fill="currentColor">
      <path d="M128,80a48,48,0,1,0,48,48A48.05,48.05,0,0,0,128,80Zm0,80a32,32,0,1,1,32-32A32,32,0,0,1,128,160Zm88-29.84q.06-2.16,0-4.32l14.92-18.64a8,8,0,0,0,1.48-7.06,107.21,107.21,0,0,0-10.88-26.25,8,8,0,0,0-6-3.93l-23.72-2.64q-1.48-1.56-3-3L186,40.54a8,8,0,0,0-3.94-6,107.71,107.71,0,0,0-26.25-10.87,8,8,0,0,0-7.06,1.49L130.16,40Q128,40,125.84,40L107.2,25.11a8,8,0,0,0-7.06-1.48A107.6,107.6,0,0,0,73.89,34.51a8,8,0,0,0-3.93,6L67.32,64.27q-1.56,1.49-3,3L40.54,70a8,8,0,0,0-6,3.94,107.71,107.71,0,0,0-10.87,26.25,8,8,0,0,0,1.49,7.06L40,125.84Q40,128,40,130.16L25.11,148.8a8,8,0,0,0-1.48,7.06,107.21,107.21,0,0,0,10.88,26.25,8,8,0,0,0,6,3.93l23.72,2.64q1.49,1.56,3,3L70,215.46a8,8,0,0,0,3.94,6,107.71,107.71,0,0,0,26.25,10.87,8,8,0,0,0,7.06-1.49L125.84,216q2.16.06,4.32,0l18.64,14.92a8,8,0,0,0,7.06,1.48,107.21,107.21,0,0,0,26.25-10.88,8,8,0,0,0,3.93-6l2.64-23.72q1.56-1.48,3-3L215.46,186a8,8,0,0,0,6-3.94,107.71,107.71,0,0,0,10.87-26.25,8,8,0,0,0-1.49-7.06Zm-16.1-6.5a73.93,73.93,0,0,1,0,8.68,8,8,0,0,0,1.74,5.48l14.19,17.73a91.57,91.57,0,0,1-6.23,15L187,173.11a8,8,0,0,0-5.1,2.64,74.11,74.11,0,0,1-6.14,6.14,8,8,0,0,0-2.64,5.1l-2.51,22.58a91.32,91.32,0,0,1-15,6.23l-17.74-14.19a8,8,0,0,0-5-1.75h-.48a73.93,73.93,0,0,1-8.68,0,8,8,0,0,0-5.48,1.74L100.45,215.8a91.57,91.57,0,0,1-15-6.23L82.89,187a8,8,0,0,0-2.64-5.1,74.11,74.11,0,0,1-6.14-6.14,8,8,0,0,0-5.1-2.64L46.43,170.6a91.32,91.32,0,0,1-6.23-15l14.19-17.74a8,8,0,0,0,1.74-5.48,73.93,73.93,0,0,1,0-8.68,8,8,0,0,0-1.74-5.48L40.2,100.45a91.57,91.57,0,0,1,6.23-15L69,82.89a8,8,0,0,0,5.1-2.64,74.11,74.11,0,0,1,6.14-6.14A8,8,0,0,0,82.89,69L85.4,46.43a91.32,91.32,0,0,1,15-6.23l17.74,14.19a8,8,0,0,0,5.48,1.74,73.93,73.93,0,0,1,8.68,0,8,8,0,0,0,5.48-1.74L155.55,40.2a91.57,91.57,0,0,1,15,6.23L173.11,69a8,8,0,0,0,2.64,5.1,74.11,74.11,0,0,1,6.14,6.14,8,8,0,0,0,5.1,2.64l22.58,2.51a91.32,91.32,0,0,1,6.23,15l-14.19,17.74A8,8,0,0,0,199.87,123.66Z" />
    </svg>
  );
}

/** Phosphor broom (regular): Clean up. */
export function BroomIcon() {
  return (
    <svg aria-hidden="true" viewBox="0 0 256 256" fill="currentColor">
      <path d="M235.5,216.81c-22.56-11-35.5-34.58-35.5-64.8V134.73a15.94,15.94,0,0,0-10.09-14.87L165,110a8,8,0,0,1-4.48-10.34l21.32-53a28,28,0,0,0-16.1-37,28.14,28.14,0,0,0-35.82,16,.61.61,0,0,0,0,.12L108.9,79a8,8,0,0,1-10.37,4.49L73.11,73.14A15.89,15.89,0,0,0,55.74,76.8C34.68,98.45,24,123.75,24,152a111.45,111.45,0,0,0,31.18,77.53A8,8,0,0,0,61,232H232a8,8,0,0,0,3.5-15.19ZM67.14,88l25.41,10.3a24,24,0,0,0,31.23-13.45l21-53c2.56-6.11,9.47-9.27,15.43-7a12,12,0,0,1,6.88,15.92L145.69,93.76a24,24,0,0,0,13.43,31.14L184,134.73V152c0,.33,0,.66,0,1L55.77,101.71A108.84,108.84,0,0,1,67.14,88Zm48,128a87.53,87.53,0,0,1-24.34-42,8,8,0,0,0-15.49,4,105.16,105.16,0,0,0,18.36,38H64.44A95.54,95.54,0,0,1,40,152a85.9,85.9,0,0,1,7.73-36.29l137.8,55.12c3,18,10.56,33.48,21.89,45.16Z" />
    </svg>
  );
}

export function PlusIcon() {
  return (
    <svg aria-hidden="true" viewBox="0 0 256 256" fill="currentColor">
      <path d="M224,128a8,8,0,0,1-8,8H136v80a8,8,0,0,1-16,0V136H40a8,8,0,0,1,0-16h80V40a8,8,0,0,1,16,0v80h80A8,8,0,0,1,224,128Z" />
    </svg>
  );
}

/** Phosphor warning (fill). */
export function WarningIcon() {
  return (
    <svg aria-hidden="true" viewBox="0 0 256 256" fill="currentColor">
      <path d="M236.8,188.09,149.35,36.22h0a24.76,24.76,0,0,0-42.7,0L19.2,188.09a23.51,23.51,0,0,0,0,23.72A24.35,24.35,0,0,0,40.55,224h174.9a24.35,24.35,0,0,0,21.33-12.19A23.51,23.51,0,0,0,236.8,188.09ZM120,104a8,8,0,0,1,16,0v40a8,8,0,0,1-16,0Zm8,88a12,12,0,1,1,12-12A12,12,0,0,1,128,192Z" />
    </svg>
  );
}

export function ChevronDown() {
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 12 12"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M3 4.5l3 3 3-3" />
    </svg>
  );
}

export function ChevronUp() {
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 12 12"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M3 7.5l3-3 3 3" />
    </svg>
  );
}

export function TickIcon() {
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M3.5 8.5l3 3 6-7" />
    </svg>
  );
}

export function DropArrow() {
  return (
    <svg
      aria-hidden="true"
      className="drop-arrow"
      width="24"
      height="24"
      viewBox="0 0 24 24"
      fill="none"
      stroke="var(--faint)"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M12 4v15" />
      <path d="M6 13l6 6 6-6" />
    </svg>
  );
}

/** 40 even dashes, 10 per side. */
/** 40 even dashes, 10 per side: the rect fills its frame and pathLength
 * keeps the dash pattern proportional. On hover the dashes march around it
 * (app.css). */
export function DropOutline() {
  return (
    <span className="drop-frame" aria-hidden="true">
      <svg
        aria-hidden="true"
        className="drop-outline"
        width="100%"
        height="100%"
        fill="none"
      >
        <rect
          width="100%"
          height="100%"
          rx="15.25"
          pathLength="400"
          stroke="var(--edge2)"
          strokeWidth="1.5"
          strokeLinecap="round"
          strokeDasharray="2.84 7.16"
          strokeDashoffset="1.42"
        />
      </svg>
    </span>
  );
}

const PIE = 16.101;
const MIN_PIE = 0.08;

/** Decorative: the wrapper carries the label and tooltip. */
/** Phosphor dots-three (bold), for a row's actions button. */
export function DotsThreeIcon() {
  return (
    <svg aria-hidden="true" viewBox="0 0 256 256" fill="currentColor">
      <path d="M144,128a16,16,0,1,1-16-16A16,16,0,0,1,144,128ZM60,112a16,16,0,1,0,16,16A16,16,0,0,0,60,112Zm136,0a16,16,0,1,0,16,16A16,16,0,0,0,196,112Z" />
    </svg>
  );
}

export function StatusIcon({ item }: { item: Item }) {
  const common = {
    width: 18,
    height: 18,
    viewBox: "0 0 18 18",
    fill: "none",
  } as const;
  switch (item.status) {
    case "waiting":
      return (
        <svg aria-hidden="true" {...common}>
          <circle
            cx="9"
            cy="9"
            r="7"
            stroke="var(--faint)"
            strokeWidth="1.5"
            strokeLinecap="round"
            strokeDasharray="0.900 3.498"
            transform="rotate(-90 9 9)"
          />
        </svg>
      );
    case "compressing": {
      // At least 8% so a video that has just started visibly has.
      const progress = Math.min(1, Math.max(MIN_PIE, item.progress));
      return (
        <svg aria-hidden="true" {...common}>
          <circle cx="9" cy="9" r="7" stroke="var(--prog)" strokeWidth="1.5" />
          <circle
            cx="9"
            cy="9"
            r="2.5625"
            stroke="var(--prog)"
            strokeWidth="5.125"
            strokeDasharray={`${(progress * PIE).toFixed(3)} ${PIE}`}
            transform="rotate(-90 9 9)"
          />
        </svg>
      );
    }
    case "done":
      return (
        <svg aria-hidden="true" {...common}>
          <circle cx="9" cy="9" r="8" fill="var(--ok)" />
          <path
            d="M5.5 9.2l2.3 2.3 4.7-4.9"
            stroke="var(--icg)"
            strokeWidth="1.25"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );
    case "skipped":
      return (
        <svg aria-hidden="true" {...common}>
          <circle cx="9" cy="9" r="8" fill="var(--skip)" />
          <path
            d="M5.8 9h6M9.6 6.6L12 9l-2.4 2.4"
            stroke="var(--icg)"
            strokeWidth="1.25"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );
    case "cancelled":
      // Filled minus-circle, grey like Skipped.
      return (
        <svg aria-hidden="true" {...common}>
          <circle cx="9" cy="9" r="8" fill="var(--skip)" />
          <path
            d="M5.6 9h6.8"
            stroke="var(--icg)"
            strokeWidth="1.25"
            strokeLinecap="round"
          />
        </svg>
      );
    case "failed":
      return (
        <svg aria-hidden="true" {...common}>
          <circle cx="9" cy="9" r="8" fill="var(--bad)" />
          <path
            d="M9 5.6v4.2"
            stroke="var(--icg)"
            strokeWidth="1.25"
            strokeLinecap="round"
          />
          <circle cx="9" cy="12.3" r="0.8" fill="var(--icg)" />
        </svg>
      );
  }
}
