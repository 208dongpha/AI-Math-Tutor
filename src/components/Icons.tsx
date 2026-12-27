type IconProps = {
  className?: string;
};

const baseProps = {
  "aria-hidden": true,
  focusable: "false" as const,
  width: 18,
  height: 18,
  viewBox: "0 0 24 24",
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 1.8,
  strokeLinecap: "round" as const,
  strokeLinejoin: "round" as const,
};

export function BrandMark({ className }: IconProps) {
  return (
    <svg {...baseProps} className={className} width={22} height={22} strokeWidth={1.7}>
      <path d="M2.5 17.5c3.2 0 3.4-9.5 6.8-9.5s3.6 9.5 7 9.5c1.6 0 2.6-1.6 3.2-3.2" />
      <path d="M15.2 10.4l4.8-5.2" />
      <circle cx="19.4" cy="5.8" r="1.4" fill="currentColor" stroke="none" />
    </svg>
  );
}

export function OverviewIcon({ className }: IconProps) {
  return (
    <svg {...baseProps} className={className}>
      <rect x="3" y="3" width="7" height="7" rx="1.5" />
      <rect x="14" y="3" width="7" height="7" rx="1.5" />
      <rect x="3" y="14" width="7" height="7" rx="1.5" />
      <rect x="14" y="14" width="7" height="7" rx="1.5" />
    </svg>
  );
}

export function ConnectionIcon({ className }: IconProps) {
  return (
    <svg {...baseProps} className={className}>
      <path d="M9 15l6-6" />
      <path d="M7.5 12.5l-2 2a3.5 3.5 0 004.95 4.95l2-2" />
      <path d="M16.5 11.5l2-2a3.5 3.5 0 00-4.95-4.95l-2 2" />
    </svg>
  );
}

export function SettingsIcon({ className }: IconProps) {
  return (
    <svg {...baseProps} className={className}>
      <path d="M4 7h10" />
      <path d="M18 7h2" />
      <circle cx="16" cy="7" r="2" />
      <path d="M4 17h2" />
      <path d="M10 17h10" />
      <circle cx="8" cy="17" r="2" />
    </svg>
  );
}

export function ChatIcon({ className }: IconProps) {
  return (
    <svg {...baseProps} className={className}>
      <path d="M4 6a2 2 0 012-2h12a2 2 0 012 2v8a2 2 0 01-2 2H9l-5 4z" />
      <path d="M8 9h8" />
      <path d="M8 12h5" />
    </svg>
  );
}

export function CollapseSidebarIcon({ className }: IconProps) {
  return (
    <svg {...baseProps} className={className}>
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <path d="M9 4v16" />
      <path d="M15 9l-3 3 3 3" />
    </svg>
  );
}

export function ExpandSidebarIcon({ className }: IconProps) {
  return (
    <svg {...baseProps} className={className}>
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <path d="M9 4v16" />
      <path d="M13 9l3 3-3 3" />
    </svg>
  );
}

export function TutorIcon({ className }: IconProps) {
  return (
    <svg {...baseProps} className={className}>
      <path d="M3 9l9-5 9 5-9 5z" />
      <path d="M7 12v4c3 1.8 7 1.8 10 0v-4" />
      <path d="M21 9v5" />
    </svg>
  );
}

export function PracticeIcon({ className }: IconProps) {
  return (
    <svg {...baseProps} className={className}>
      <path d="M4 17l5-5 4 3 7-9" />
      <path d="M17 6h3v3" />
    </svg>
  );
}

export function InspectorIcon({ className }: IconProps) {
  return (
    <svg {...baseProps} className={className}>
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <path d="M15 4v16" />
    </svg>
  );
}

export function RefreshIcon({ className }: IconProps) {
  return (
    <svg {...baseProps} className={className}>
      <path d="M20 11a8 8 0 10-2.34 5.66" />
      <path d="M20 4v7h-7" />
    </svg>
  );
}

export function PlayIcon({ className }: IconProps) {
  return (
    <svg {...baseProps} className={className}>
      <path d="M8 5.5l10 6.5-10 6.5z" />
    </svg>
  );
}

const windowControlProps = {
  "aria-hidden": true,
  focusable: "false" as const,
  width: 14,
  height: 14,
  viewBox: "0 0 10 10",
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 1.2,
  strokeLinecap: "round" as const,
  strokeLinejoin: "round" as const,
};

export function MinimizeWindowIcon({ className }: IconProps) {
  return (
    <svg {...windowControlProps} className={className}>
      <path d="M2 7.5h6" />
    </svg>
  );
}

export function MaximizeWindowIcon({ className }: IconProps) {
  return (
    <svg {...windowControlProps} className={className}>
      <rect x="2" y="2" width="6" height="6" />
    </svg>
  );
}

export function RestoreWindowIcon({ className }: IconProps) {
  return (
    <svg {...windowControlProps} className={className}>
      <path d="M3 3h4v4" />
      <path d="M2.5 6.5h4v4h-4z" />
    </svg>
  );
}

export function CloseWindowIcon({ className }: IconProps) {
  return (
    <svg {...windowControlProps} className={className}>
      <path d="M2.5 2.5l5 5" />
      <path d="M7.5 2.5l-5 5" />
    </svg>
  );
}
