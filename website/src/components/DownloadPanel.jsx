const RELEASE = 'https://github.com/salamandix/hop/releases/download/v0.1.3'

const ASSETS = [
  { name: 'hop_0.1.3_amd64.deb', desc: 'Debian / Ubuntu — x86_64', size: '1.34 MB', url: `${RELEASE}/hop_0.1.3_amd64.deb` },
  { name: 'hop_0.1.3_arm64.deb', desc: 'Debian / Ubuntu — arm64', size: '1.27 MB', url: `${RELEASE}/hop_0.1.3_arm64.deb` },
  { name: 'hop-0.1.3-1.x86_64.rpm', desc: 'Fedora / RHEL / openSUSE — x86_64', size: '1.38 MB', url: `${RELEASE}/hop-0.1.3-1.x86_64.rpm` },
  { name: 'hop-0.1.3-1.aarch64.rpm', desc: 'Fedora / RHEL / openSUSE — aarch64', size: '1.29 MB', url: `${RELEASE}/hop-0.1.3-1.aarch64.rpm` },
  { name: 'hop-x86_64-unknown-linux-gnu', desc: 'Raw binary — x86_64', size: '3.08 MB', url: `${RELEASE}/hop-x86_64-unknown-linux-gnu` },
  { name: 'hop-aarch64-unknown-linux-gnu', desc: 'Raw binary — aarch64', size: '2.76 MB', url: `${RELEASE}/hop-aarch64-unknown-linux-gnu` },
]

export default function DownloadPanel() {
  return (
    <div className="download-panel">
      <div className="download-head">
        <div>
          <span className="eyebrow download-kicker">// downloads</span>
          <h3>v0.1.3 <span className="download-tag">latest</span></h3>
        </div>
        <a
          className="download-all"
          href="https://github.com/salamandix/hop/releases"
          target="_blank"
          rel="noopener noreferrer"
        >
          All releases ↗
        </a>
      </div>

      <div className="download-grid">
        {ASSETS.map((a) => (
          <a key={a.name} className="download-item" href={a.url}>
            <span className="download-icon" aria-hidden="true">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                <path d="M12 3v12m0 0l-4-4m4 4l4-4M4 19h16" />
              </svg>
            </span>
            <span className="download-meta">
              <span className="download-name">{a.name}</span>
              <span className="download-desc">{a.desc}</span>
            </span>
            <span className="download-size">{a.size}</span>
          </a>
        ))}
      </div>
    </div>
  )
}
