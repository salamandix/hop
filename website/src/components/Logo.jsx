export default function Logo({ size = 32 }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      role="img"
      aria-label="hop logo"
      style={{ display: 'block' }}
    >
      <rect x="2" y="2" width="60" height="60" rx="14" fill="#141d30" />
      <rect
        x="2"
        y="2"
        width="60"
        height="60"
        rx="14"
        fill="none"
        stroke="#f5b942"
        strokeOpacity="0.5"
        strokeWidth="2.5"
      />
      <path
        d="M17 44 L31 21 L47 21 L33 44 Z"
        fill="none"
        stroke="#f5b942"
        strokeWidth="4"
        strokeLinejoin="round"
      />
      <path
        d="M23 32 L41 32"
        stroke="#2fd4c4"
        strokeWidth="3.2"
        strokeLinecap="round"
        strokeDasharray="4 5"
      />
    </svg>
  )
}
