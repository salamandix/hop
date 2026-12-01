import { useState } from 'react'
import Logo from './Logo'

const SECTIONS = [
  { id: 'why', label: 'Why' },
  { id: 'how', label: 'How it works' },
  { id: 'quickstart', label: 'Quick start' },
  { id: 'config', label: 'Config' },
  { id: 'agent', label: 'Agent skill' },
  { id: 'readiness', label: 'Readiness' },
]

export default function Nav() {
  const [open, setOpen] = useState(false)

  return (
    <>
      <header className="nav">
        <div className="container nav-inner">
          <a href="#top" className="brand" aria-label="hop — High Occupancy Ports">
            <span className="brand-mark">
              <Logo size={22} />
            </span>
            <span className="brand-name">
              hop<em>.</em>
            </span>
            <span className="brand-tag">high occupancy ports</span>
          </a>

          <nav aria-label="Primary">
            <ul className="nav-links">
              {SECTIONS.map((s) => (
                <li key={s.id}>
                  <a href={`#${s.id}`}>{s.label}</a>
                </li>
              ))}
            </ul>
          </nav>

          <a
            href="https://github.com/salamandix/hop"
            target="_blank"
            rel="noopener noreferrer"
            className="nav-github"
            aria-label="hop on GitHub"
          >
            <svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
              <path d="M12 .5C5.65.5.5 5.65.5 12c0 5.08 3.29 9.39 7.86 10.91.58.11.79-.25.79-.56 0-.27-.01-1.17-.02-2.12-3.2.7-3.87-1.36-3.87-1.36-.52-1.33-1.28-1.68-1.28-1.68-1.04-.71.08-.7.08-.7 1.15.08 1.76 1.19 1.76 1.19 1.03 1.76 2.7 1.25 3.36.96.1-.75.4-1.25.72-1.54-2.55-.29-5.24-1.28-5.24-5.68 0-1.26.45-2.28 1.19-3.09-.12-.29-.52-1.46.11-3.04 0 0 .97-.31 3.18 1.18a11.05 11.05 0 0 1 5.8 0c2.2-1.49 3.17-1.18 3.17-1.18.63 1.58.23 2.75.11 3.04.74.81 1.19 1.83 1.19 3.09 0 4.41-2.7 5.38-5.26 5.67.41.36.78 1.06.78 2.14 0 1.54-.01 2.78-.01 3.16 0 .31.21.68.8.56A11.51 11.51 0 0 0 23.5 12C23.5 5.65 18.35.5 12 .5Z" />
            </svg>
            <span>GitHub</span>
          </a>

          <a href="#quickstart" className="nav-cta">
            Get started →
          </a>

          <button
            className="nav-toggle"
            onClick={() => setOpen((v) => !v)}
            aria-expanded={open}
            aria-label="Toggle navigation"
          >
            {open ? '✕' : '☰'}
          </button>
        </div>
      </header>

      {open && (
        <nav className="nav-sheet" aria-label="Mobile">
          {SECTIONS.map((s) => (
            <a key={s.id} href={`#${s.id}`} onClick={() => setOpen(false)}>
              {s.label}
            </a>
          ))}
          <a
            href="https://github.com/salamandix/hop"
            target="_blank"
            rel="noopener noreferrer"
            onClick={() => setOpen(false)}
          >
            GitHub ↗
          </a>
          <a href="#quickstart" onClick={() => setOpen(false)} style={{ color: 'var(--accent)' }}>
            Get started →
          </a>
        </nav>
      )}
    </>
  )
}
