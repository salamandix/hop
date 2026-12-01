import Reveal from './Reveal'
import CodeBlock from './CodeBlock'
import DownloadPanel from './DownloadPanel'

const INSTALL = `# install the deb or rpm, then
sudo systemctl enable --now hop

# the service listens on port 8443 by default —
# tune it in /etc/hop/config.yaml`

const ENABLE_TLS = `# all protocols ship disabled — rename the .off away to enable one
sudo mv /etc/hop/protocols/01-tls.yaml.off /etc/hop/protocols/01-tls.yaml
sudo systemctl restart hop

# TLS forwarding is live. Dry-run the merged config anytime:
hop -c /etc/hop --check`

const FROM_SOURCE = `cargo build --release

# dry-run: merge + validate + print the decision table,
# then run the 21 built-in regression cases
./target/release/hop -c ../protocols.yaml --check
./target/release/hop -c ../protocols.yaml --test

# actually listen — override the port with -l or LISTEN_PORT
./target/release/hop -c ../protocols.yaml

# or: ./target/release/hop -l 9443 -c ../protocols.yaml`

export default function QuickStart() {
  return (
    <section id="quickstart">
      <div className="container">
        <Reveal>
          <div className="section-head">
            <div className="eyebrow">quick start</div>
            <h2>
              From install to <span className="accent">listening</span>
            </h2>
            <p className="section-sub">
              Packaged or built from source — the flow is the same: build, dry-run, test, then listen.
            </p>
          </div>
        </Reveal>

        <Reveal delay={0}>
          <DownloadPanel />
        </Reveal>

        <div className="card-grid">
          <Reveal delay={0}>
            <CodeBlock code={INSTALL} lang="bash" title="install" />
          </Reveal>
          <Reveal delay={1}>
            <CodeBlock code={ENABLE_TLS} lang="bash" title="enable a protocol" />
          </Reveal>
        </div>

        <Reveal delay={2} className="full-width">
          <div style={{ marginTop: 18 }}>
            <CodeBlock code={FROM_SOURCE} lang="bash" title="from source" />
          </div>
        </Reveal>
      </div>
    </section>
  )
}
