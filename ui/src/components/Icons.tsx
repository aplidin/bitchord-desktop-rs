export function BitChordLogoMark({ size = 22 }: { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 32 32"
      fill="none"
      aria-hidden="true"
    >
      <rect width="32" height="32" rx="8" fill="currentColor" fillOpacity="0.16" />
      <path
        d="M12.5 22.5a3 3 0 1 1-2.5-2.96V10.6c0-.62.43-1.15 1.04-1.28l9.6-2.06c.8-.17 1.56.44 1.56 1.26v9.48a3 3 0 1 1-2.2-2.89v-5.3l-7.5 1.6v11.09Z"
        fill="currentColor"
      />
    </svg>
  );
}

export function WinMinimizeIcon() {
  return (
    <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true">
      <path d="M0 5h10" stroke="currentColor" strokeWidth="1" />
    </svg>
  );
}

export function WinMaximizeIcon({ maximized }: { maximized: boolean }) {
  if (maximized) {
    return (
      <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true">
        <rect x="0.5" y="2.5" width="7" height="7" stroke="currentColor" strokeWidth="1" />
        <path d="M2.5 2.5V0.5H9.5V7.5H7.5" stroke="currentColor" strokeWidth="1" />
      </svg>
    );
  }
  return (
    <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true">
      <rect x="0.5" y="0.5" width="9" height="9" stroke="currentColor" strokeWidth="1" />
    </svg>
  );
}

export function WinCloseIcon() {
  return (
    <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true">
      <path d="M0.75 0.75L9.25 9.25M9.25 0.75L0.75 9.25" stroke="currentColor" strokeWidth="1.1" />
    </svg>
  );
}
