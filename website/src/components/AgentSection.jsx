import Reveal from './Reveal'

export default function AgentSection() {
  return (
    <section id="agent">
      <div className="container">
        <Reveal>
          <div className="agent-panel">
            <div>
              <span className="prompt-mark">// let an AI agent write the rule</span>
              <p className="agent-quote">
                <span className="quote-mark">“</span>Add Memcached to hop. Backend on 127.0.0.1, port
                11211.<span className="quote-mark">”</span>
              </p>
              <p style={{ marginTop: 22, color: 'var(--muted)', fontSize: 14.5, lineHeight: 1.7 }}>
                A ready-made agent skill lives at{' '}
                <code style={{ fontFamily: 'var(--mono)', fontSize: '0.86em', color: 'var(--teal)' }}>
                  skills/hop-protocol-rule/SKILL.md
                </code>
                . Open the repository in your agent and ask. You get a new file under{' '}
                <code style={{ fontFamily: 'var(--mono)', fontSize: '0.86em', color: 'var(--teal)' }}>
                  config_examples/protocols/
                </code>
                , a backend line in <code style={{ fontFamily: 'var(--mono)', fontSize: '0.86em', color: 'var(--teal)' }}>config.yaml</code>, and
                regression cases — already validated.
              </p>
            </div>

            <div className="agent-right">
              <div className="mini-card">
                <h4>what the skill walks through</h4>
                <ul>
                  <li>Deciding whether the client or the server speaks first</li>
                  <li>Pinning the signature from the spec, not guessing</li>
                  <li>Static conditions over <code style={{ fontFamily: 'var(--mono)' }}>expr</code> / <code style={{ fontFamily: 'var(--mono)' }}>regex</code> when possible</li>
                  <li>Avoiding prefix conflicts</li>
                  <li>Writing tests that can actually fail</li>
                  <li>Verifying with <code style={{ fontFamily: 'var(--mono)' }}>hop --check</code> / <code style={{ fontFamily: 'var(--mono)' }}>--test</code></li>
                </ul>
              </div>
              <div className="mini-card">
                <h4>honesty</h4>
                <p>
                  Review the signature against a real capture before trusting it in production — the
                  agent reports exactly what it inferred.
                </p>
              </div>
            </div>
          </div>
        </Reveal>
      </div>
    </section>
  )
}
