import type { ReactNode } from 'react';

export type PracticeIconName = 'pedalboard' | 'tools' | 'mix' | 'source' | 'shortcuts';

const PATHS: Record<PracticeIconName, ReactNode> = {
  pedalboard: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="3" />
      <circle cx="8" cy="10" r="1.8" />
      <circle cx="16" cy="10" r="1.8" />
      <path d="M8 15.5h4M16 15.5h.01" />
      <path d="M12 4v3" />
    </>
  ),
  tools: (
    <>
      <path d="M4 7h9M17 7h3M4 17h3M11 17h9" />
      <circle cx="15" cy="7" r="2.2" />
      <circle cx="9" cy="17" r="2.2" />
      <path d="M4 12h16" opacity=".35" />
    </>
  ),
  mix: (
    <>
      <path d="M6 4v16M12 4v16M18 4v16" />
      <rect x="3.7" y="8" width="4.6" height="3.2" rx="1" fill="currentColor" stroke="none" />
      <rect x="9.7" y="13" width="4.6" height="3.2" rx="1" fill="currentColor" stroke="none" />
      <rect x="15.7" y="6.5" width="4.6" height="3.2" rx="1" fill="currentColor" stroke="none" />
    </>
  ),
  source: (
    <>
      <path d="M4 12h2l1.6-5 2.6 10 2.2-8 1.8 5 1.4-3H20" />
      <circle cx="19" cy="6" r="1.4" fill="currentColor" stroke="none" />
    </>
  ),
  shortcuts: (
    <>
      <rect x="2.5" y="5.5" width="19" height="13" rx="2.5" />
      <path d="M6.5 9.5h.01M10 9.5h.01M13.5 9.5h.01M17 9.5h.01M7 13h.01M10.5 13h.01M14 13h.01M17.5 13h.01M8 15.5h8" />
    </>
  ),
};

export default function PracticeIcon({ name }: { name: PracticeIconName }) {
  return (
    <svg
      viewBox="0 0 24 24"
      width="20"
      height="20"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.1"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      {PATHS[name]}
    </svg>
  );
}
