export function MyPassLogo({ size = 36 }: { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 128 128"
      xmlns="http://www.w3.org/2000/svg"
      className="shrink-0"
      aria-label="MyPass"
    >
      <defs>
        <linearGradient id="mypass-logo-grad" x1="0%" y1="100%" x2="100%" y2="0%">
          <stop offset="0%" style={{ stopColor: "var(--accent-grad-start)" }} />
          <stop offset="55%" style={{ stopColor: "var(--accent)" }} />
          <stop offset="100%" style={{ stopColor: "var(--accent-grad-end)" }} />
        </linearGradient>
      </defs>
      <rect x="0" y="0" width="128" height="128" rx="28" fill="url(#mypass-logo-grad)" />
      <path
        d="M64 18 L102 34 C102 74 88 97 64 111 C40 97 26 74 26 34 Z"
        fill="#FFFFFF"
      />
      <circle cx="64" cy="57" r="10.5" fill="#1E293B" />
      <path d="M59 63 L69 63 L72 82 L56 82 Z" fill="#1E293B" />
    </svg>
  );
}
