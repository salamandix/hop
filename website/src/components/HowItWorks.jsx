import Reveal from './Reveal'

const STEPS = [
  {
    no: 'STEP 01',
    title: 'Listen',
    body: 'One OS port — 8443 by default (tune it in /etc/hop/config.yaml). One process, no HA story, no proxies.',
  },
  {
    no: 'STEP 02',
    title: 'Sniff',
    body: 'Read the first N bytes — 128 by default, 1.5s timeout — and coalesce a split first packet for up to 50 ms.',
  },
  {
    no: 'STEP 03',
    title: 'Match',
    body: 'Prefix rules (ascii / hex), range, expr (a hardened integer mini-language) or byte-mode regex — or, for server-first protocols, match the greeting instead.',
  },
  {
    no: 'STEP 04',
    title: 'Pipe',
    body: 'Hand the same connection to the matched backend. GC-free forwarding, zero per-connection allocations, panics contained per connection.',
  },
]

export default function HowItWorks() {
  return (
    <section id="how" style={{ paddingTop: 20 }}>
      <div className="container">
        <Reveal>
          <div className="section-head">
            <div className="eyebrow">how it works</div>
            <h2>
              Four steps, <span className="teal">one connection</span>
            </h2>
            <p className="section-sub">
              Every connection runs the same pipeline. Nothing is templated, proxied or buffered — hop
              just decides who it talks to.
            </p>
          </div>
        </Reveal>

        <Reveal delay={1}>
          <div className="pipeline">
            {STEPS.map((s) => (
              <div className="pipe-step" key={s.no}>
                <div className="step-no">{s.no}</div>
                <h4>{s.title}</h4>
                <p>{s.body}</p>
              </div>
            ))}
          </div>
        </Reveal>

        <Reveal delay={2}>
          <div className="pipeline-note">
            <span className="tag">SERVER-FIRST</span>
            <p>
              <strong>Server-speaks-first protocols</strong> — MySQL, VNC, RDP and friends — never send
              a packet to sniff. When the client stays silent, hop connects to the backend, reads the
              server greeting, matches on <em>that</em>, and forwards the same connection — the client
              sees exactly one greeting, exactly as if hop weren't there.
            </p>
          </div>
        </Reveal>
      </div>
    </section>
  )
}
