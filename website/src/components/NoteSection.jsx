import Reveal from './Reveal'

const TEMPLATES = [
  'TLS',
  'HTTP',
  'Redis',
  'MySQL',
  'PostgreSQL',
  'SSH',
  'MongoDB',
  'RDP',
  'VNC',
]

export default function NoteSection() {
  return (
    <section id="more">
      <div className="container">
        <Reveal>
          <div className="callout">
            <div className="callout-icon">!</div>
            <div>
              <h4>A deliberate boundary: no HTTP Host-header routing</h4>
              <p>
                hop routes <strong>by protocol only</strong> (sniffing the first bytes) — HTTP vhost /
                name-based dispatch is <strong>not implemented, and that's deliberate</strong>: it's
                nginx's job. Need name-based dispatch? Layer nginx in and point hop's HTTP backend at
                it.
              </p>
            </div>
          </div>
        </Reveal>

        <Reveal delay={1}>
          <div className="section-head" style={{ marginTop: 64, marginBottom: 26 }}>
            <div className="eyebrow">more</div>
            <h2 style={{ fontSize: 'clamp(22px, 3vw, 30px)' }}>
              Config as a <span className="accent">directory</span>
            </h2>
            <p className="section-sub">
              <code>-c</code> also accepts a directory: all <code>*.yaml</code> files load in order,
              globals override, and same-name protocols append branches. Split one file per protocol —
              nine ready-made templates ship in <code>config_examples/</code>:
            </p>
          </div>
        </Reveal>

        <Reveal delay={1}>
          <div className="template-grid">
            {TEMPLATES.map((t) => (
              <div className="template-item" key={t}>
                <span>{t.toLowerCase()}-protocol.yaml</span>
                <span className="ext">.off</span>
              </div>
            ))}
          </div>
        </Reveal>
      </div>
    </section>
  )
}
