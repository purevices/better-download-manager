import type { SVGProps } from "react";
import type { Category } from "../lib/types";

type P = SVGProps<SVGSVGElement> & { size?: number };

function Svg({ size = 16, children, ...rest }: P & { children: React.ReactNode }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      {...rest}
    >
      {children}
    </svg>
  );
}

export const Icon = {
  Plus: (p: P) => (
    <Svg {...p}>
      <path d="M12 5v14M5 12h14" />
    </Svg>
  ),
  Search: (p: P) => (
    <Svg {...p}>
      <circle cx="11" cy="11" r="6.5" />
      <path d="m20 20-4.2-4.2" />
    </Svg>
  ),
  Menu: (p: P) => (
    <Svg {...p}>
      <path d="M4 7h16M4 12h16M4 17h10" />
    </Svg>
  ),
  ChevronDown: (p: P) => (
    <Svg {...p}>
      <path d="m6 9 6 6 6-6" />
    </Svg>
  ),
  Check: (p: P) => (
    <Svg {...p}>
      <path d="m5 12.5 4.5 4.5L19 7.5" />
    </Svg>
  ),
  Minus: (p: P) => (
    <Svg {...p}>
      <path d="M6 12h12" />
    </Svg>
  ),
  X: (p: P) => (
    <Svg {...p}>
      <path d="M6 6l12 12M18 6 6 18" />
    </Svg>
  ),
  Play: (p: P) => (
    <Svg {...p} fill="currentColor" stroke="none">
      <path d="M8 5.6v12.8a1 1 0 0 0 1.5.86l10.2-6.4a1 1 0 0 0 0-1.72L9.5 4.74A1 1 0 0 0 8 5.6Z" />
    </Svg>
  ),
  Pause: (p: P) => (
    <Svg {...p} fill="currentColor" stroke="none">
      <rect x="6.5" y="5" width="4" height="14" rx="1.2" />
      <rect x="13.5" y="5" width="4" height="14" rx="1.2" />
    </Svg>
  ),
  Retry: (p: P) => (
    <Svg {...p}>
      <path d="M4 12a8 8 0 0 1 13.7-5.6L20 8.5" />
      <path d="M20 4v4.5h-4.5" />
      <path d="M20 12a8 8 0 0 1-13.7 5.6L4 15.5" />
      <path d="M4 20v-4.5h4.5" />
    </Svg>
  ),
  Link: (p: P) => (
    <Svg {...p}>
      <path d="M10 14a4.5 4.5 0 0 0 6.4 0l3-3a4.5 4.5 0 0 0-6.4-6.4l-1 1" />
      <path d="M14 10a4.5 4.5 0 0 0-6.4 0l-3 3a4.5 4.5 0 0 0 6.4 6.4l1-1" />
    </Svg>
  ),
  Folder: (p: P) => (
    <Svg {...p}>
      <path d="M3.5 7.5a2 2 0 0 1 2-2h3.6l2 2.2h7.4a2 2 0 0 1 2 2v7.8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2Z" />
    </Svg>
  ),
  Open: (p: P) => (
    <Svg {...p}>
      <path d="M14 4h6v6" />
      <path d="M20 4 11 13" />
      <path d="M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4" />
    </Svg>
  ),
  Trash: (p: P) => (
    <Svg {...p}>
      <path d="M4.5 7h15M9.5 7V5h5v2M6.5 7l.8 11.2a2 2 0 0 0 2 1.8h5.4a2 2 0 0 0 2-1.8L17.5 7" />
    </Svg>
  ),
  Copy: (p: P) => (
    <Svg {...p}>
      <rect x="8.5" y="8.5" width="11" height="11" rx="2.2" />
      <path d="M15.5 8.5V6.5a2 2 0 0 0-2-2h-7a2 2 0 0 0-2 2v7a2 2 0 0 0 2 2h2" />
    </Svg>
  ),
  Down: (p: P) => (
    <Svg {...p}>
      <path d="M12 5v14M6 13l6 6 6-6" />
    </Svg>
  ),
  Up: (p: P) => (
    <Svg {...p}>
      <path d="M12 19V5M6 11l6-6 6 6" />
    </Svg>
  ),
  Alert: (p: P) => (
    <Svg {...p}>
      <path d="M12 4.5 2.8 19.5h18.4Z" />
      <path d="M12 10v4.2M12 17.2v.1" />
    </Svg>
  ),
  Gauge: (p: P) => (
    <Svg {...p}>
      <path d="M4.5 17a8.5 8.5 0 1 1 15 0" />
      <path d="m12 13 3.5-4" />
    </Svg>
  ),
  Settings: (p: P) => (
    <Svg {...p}>
      <circle cx="12" cy="12" r="3" />
      <path d="M19.4 15a1.6 1.6 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.6 1.6 0 0 0-1.8-.3 1.6 1.6 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.6 1.6 0 0 0-1-1.5 1.6 1.6 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.6 1.6 0 0 0 .3-1.8 1.6 1.6 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.6 1.6 0 0 0 1.5-1 1.6 1.6 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.6 1.6 0 0 0 1.8.3H9a1.6 1.6 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.6 1.6 0 0 0 1 1.5 1.6 1.6 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.6 1.6 0 0 0-.3 1.8V9a1.6 1.6 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.6 1.6 0 0 0-1.5 1Z" />
    </Svg>
  ),
  Sort: (p: P) => (
    <Svg {...p}>
      <path d="M4 7h16M7 12h10M10 17h4" />
    </Svg>
  ),
  Filter: (p: P) => (
    <Svg {...p}>
      <path d="M4 5.5h16l-6.2 7.3v5.4l-3.6 1.8v-7.2Z" />
    </Svg>
  ),
  Wifi: (p: P) => (
    <Svg {...p}>
      <path d="M2.5 9a14 14 0 0 1 19 0" />
      <path d="M5.5 12.5a9.5 9.5 0 0 1 13 0" />
      <path d="M8.7 16a5 5 0 0 1 6.6 0" />
      <path d="M12 19.5v.01" strokeWidth={2.6} />
    </Svg>
  ),
  Panel: (p: P) => (
    <Svg {...p}>
      <rect x="3.5" y="4.5" width="17" height="15" rx="2.5" />
      <path d="M3.5 14h17" />
    </Svg>
  ),
  Globe: (p: P) => (
    <Svg {...p}>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M3.8 9.2h16.4M3.8 14.8h16.4" />
      <ellipse cx="12" cy="12" rx="3.7" ry="8.5" />
    </Svg>
  ),
  ArrowRight: (p: P) => (
    <Svg {...p}>
      <path d="M5 12h14M13 6l6 6-6 6" />
    </Svg>
  ),
  Minimize: (p: P) => (
    <Svg {...p} strokeWidth={1.2}>
      <path d="M6 12h12" />
    </Svg>
  ),
  Maximize: (p: P) => (
    <Svg {...p} strokeWidth={1.2}>
      <rect x="6.5" y="6.5" width="11" height="11" rx="1.5" />
    </Svg>
  ),
  Close: (p: P) => (
    <Svg {...p} strokeWidth={1.2}>
      <path d="M7 7l10 10M17 7 7 17" />
    </Svg>
  ),
  Logo: (p: P) => (
    // The app mark: a download arrow inside a 70% progress ring (matches assets/logo-mark.svg).
    <Svg {...p} strokeWidth={2.1}>
      <circle cx="12" cy="12" r="9.25" strokeOpacity={0.28} />
      <circle cx="12" cy="12" r="9.25" pathLength={100} strokeDasharray="70 100" transform="rotate(-90 12 12)" />
      <path d="M12 7.6V16M8.9 12.9L12 16L15.1 12.9" />
    </Svg>
  ),
};

const CATEGORY_GLYPH: Record<Category, React.ReactNode> = {
  video: <path d="m10 9.5 4.5 2.5-4.5 2.5Z" fill="currentColor" stroke="none" />,
  audio: (
    <>
      <path d="M10.5 15.5V9.2l4.5-1v6" />
      <circle cx="9.5" cy="15.5" r="1.2" fill="currentColor" />
      <circle cx="14" cy="14.2" r="1.2" fill="currentColor" />
    </>
  ),
  archive: <path d="M12 7.5v1.5M12 10.5v1.5M12 13.5v1.5M11 16.5h2v1.5h-2z" />,
  program: (
    <>
      <rect x="8" y="9" width="8" height="7" rx="1.2" />
      <path d="M8 11.3h8" />
    </>
  ),
  document: <path d="M8.5 11h7M8.5 13.7h7M8.5 16.4h4.5" />,
  image: (
    <>
      <circle cx="10" cy="10.5" r="1.2" />
      <path d="m7.5 17 3.4-3.4 2.1 2.1 1.5-1.5 2 2.8" />
    </>
  ),
  other: <path d="M9 12.5h6M9 15.5h4" />,
};

/** A monochrome file glyph: page outline with a category mark. */
export function FileGlyph({ category, size = 18 }: { category: Category; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.5} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M6 3.5h8l4.5 4.5v11.5a1.5 1.5 0 0 1-1.5 1.5H6a1.5 1.5 0 0 1-1.5-1.5V5A1.5 1.5 0 0 1 6 3.5Z" opacity={0.9} />
      <path d="M14 3.5V8h4.5" opacity={0.55} />
      {CATEGORY_GLYPH[category]}
    </svg>
  );
}
