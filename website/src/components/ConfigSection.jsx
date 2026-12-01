import Reveal from './Reveal'
import CodeBlock from './CodeBlock'

const YAML = `listen: { addr: "0.0.0.0", port: 8443 }
sniff:  { timeout: 1.5, bytes: 128, default: http }   # timeout, sniff length, fallback backend

backends:
  ssh:   { host: 127.0.0.1, port: 22 }
  redis: { host: 127.0.0.1, port: 6379 }
  mysql: { host: 127.0.0.1, port: 3306 }

protocols:
  - name: ssh                # first packet starts with "SSH-2.0"
    direction: client
    priority: 50
    match:
      ascii: "SSH-2.0"

  - name: mysql              # client stays quiet → fetch the server greeting, byte 5 is 0x0a
    direction: server-greeting
    probe: mysql
    replay: server-greeting
    priority: 50
    match:
      all:
        - min_length: 5
        - hex_at: { offset: 4, hex: "0a" }`

export default function ConfigSection() {
  return (
    <section id="config" style={{ paddingTop: 20 }}>
      <div className="container">
        <Reveal>
          <div className="section-head">
            <div className="eyebrow">config file</div>
            <h2>
              A few lines of YAML per <span className="teal">protocol</span>
            </h2>
            <p className="section-sub">
              Plain prefixes cover most protocols. Trickier ones reach for{' '}
              <code>range</code>, <code>expr</code> — a hardened integer mini-language, e.g. MongoDB's{' '}
              <code>b[0,4] == 16 + b[8,4]</code> — or byte-mode <code>regex</code>.
            </p>
          </div>
        </Reveal>

        <div className="config-layout">
          <Reveal delay={1}>
            <CodeBlock code={YAML} lang="yaml" title="config.yaml" />
          </Reveal>

          <div className="side-panel">
            <Reveal delay={1}>
              <div className="mini-card">
                <h4>match conditions</h4>
                <ul>
                  <li>
                    <code>ascii</code> / <code>hex</code> — plain prefixes
                  </li>
                  <li>
                    <code>range</code> — byte ranges
                  </li>
                  <li>
                    <code>expr</code> — hardened integer mini-language
                  </li>
                  <li>
                    <code>regex</code> — byte-mode patterns
                  </li>
                </ul>
              </div>
            </Reveal>

            <Reveal delay={2}>
              <div className="mini-card">
                <h4>guardrails</h4>
                <ul>
                  <li>Prefix-conflict detection at load time</li>
                  <li>
                    <code>expr</code> / <code>regex</code> rules must declare{' '}
                    <code>assumes_unique: true</code>
                  </li>
                  <li>Priority-ordered, same-name protocols append branches</li>
                </ul>
              </div>
            </Reveal>

            <Reveal delay={3}>
              <div className="mini-card">
                <h4>server-greeting</h4>
                <p>
                  For silent clients: <code>direction: server-greeting</code> + <code>probe</code> +{' '}
                  <code>replay: server-greeting</code>. hop connects, reads the greeting, matches it,
                  and forwards the same connection.
                </p>
              </div>
            </Reveal>
          </div>
        </div>
      </div>
    </section>
  )
}
