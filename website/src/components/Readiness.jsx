import Reveal from './Reveal'

const LIMITS = [
  'A single process — no HA story, no health checks, no hot reload',
  'No client-IP passthrough — no PROXY protocol / transparent mode',
  'Fit for personal and small-team production use, not regulated infrastructure',
]

const HARDENED = [
  'Backend connects time out (reusing sniff.timeout) instead of hanging for the OS retry period',
  'A first packet split across TCP segments is coalesced for up to 50 ms — length-checking rules (expr, range) no longer miss intermittently',
  'Each probe backend is connected at most once per silent client',
  'A panic in one connection is contained to that connection, never aborting the process',
]

export default function Readiness() {
  return (
    <section id="readiness">
      <div className="container">
        <Reveal>
          <div className="section-head">
            <div className="eyebrow">production readiness</div>
            <h2>
              Honest limits, <span className="teal">hardened since 0.1.3</span>
            </h2>
            <p className="section-sub">
              hop is fit for personal and small-team production use — with clear limits, and a
              forwarding path that is actively hardened. Forwarding is GC-free with zero per-connection
              allocations.
            </p>
          </div>
        </Reveal>

        <Reveal delay={1}>
          <div className="readiness-grid">
            <div className="readiness-card limits">
              <h3>◤ by design</h3>
              <ul>
                {LIMITS.map((l) => (
                  <li key={l}>{l}</li>
                ))}
              </ul>
            </div>
            <div className="readiness-card hardened">
              <h3>◤ since 0.1.3</h3>
              <ul>
                {HARDENED.map((h) => (
                  <li key={h}>{h}</li>
                ))}
              </ul>
            </div>
          </div>
        </Reveal>
      </div>
    </section>
  )
}
