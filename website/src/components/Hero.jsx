const BACKENDS = [
  { name: 'ssh', port: '127.0.0.1:22', color: '#7cc4ff', y: 24 },
  { name: 'redis', port: '127.0.0.1:6379', color: '#f5b942', y: 112 },
  { name: 'mysql', port: '127.0.0.1:3306', color: '#2fd4c4', y: 200 },
  { name: 'http', port: '127.0.0.1:3000', color: '#8fddaf', y: 288 },
]

const BACKEND_H = 64

export default function Hero() {
  return (
    <section className="hero" id="top">
      <div className="container">
        <div className="hero-kicker">
          <span className="pulse" />
          High occupancy ports · Rust
        </div>

        <h1>
          One <span className="hl">port</span>,
          <br />
          every protocol.
        </h1>

        <p className="hero-sub">
          <strong>hop</strong> sits on a single TCP port, peeks at the first few bytes of each
          connection — TLS? HTTP? Redis? RDP? VNC? SSH? — then pipes the whole thing to the right
          backend. Adding a protocol costs a few lines of YAML, not a single line of Rust.
        </p>

        <div className="hero-ctas">
          <a href="#quickstart" className="btn btn-primary">
            ▸ Start in 60 seconds
          </a>
          <a href="#config" className="btn btn-ghost">
            Explore the config
          </a>
        </div>

        <p className="hero-note">$ sudo systemctl enable --now hop</p>

        {/* ---- animated diagram ---- */}
        <div className="diagram-wrap" id="diagram">
          <div className="diagram-titlebar">
            <span className="dot r" />
            <span className="dot y" />
            <span className="dot g" />
            <span>hop — port 8443, one listener, N backends</span>
          </div>
          <div className="diagram-body">
            <svg className="diagram" viewBox="0 0 920 400" role="img" aria-label="hop routes one public port to multiple protocol backends">
              {/* client → hop */}
              <path d="M 202 204 C 262 204, 296 202, 366 202" className="diagram-flow flow-main" />
              {/* hop → backends */}
              {BACKENDS.map((b) => {
                const cy = b.y + BACKEND_H / 2
                return (
                  <path
                    key={b.name}
                    d={`M 558 202 C 612 202, 612 ${cy}, 654 ${cy}`}
                    className="diagram-flow"
                    style={{ stroke: b.color, animationDelay: `${BACKENDS.indexOf(b) * 0.22}s` }}
                  />
                )
              })}

              {/* client box */}
              <rect className="box-client" x="10" y="148" width="192" height="112" rx="12" />
              <text x="106" y="196" textAnchor="middle" className="diagram-label" fontSize="15">
                client
              </text>
              <text x="106" y="224" textAnchor="middle" className="diagram-sub">
                TLS · HTTP · SSH · RDP…
              </text>
              <text x="106" y="244" textAnchor="middle" className="diagram-sub">
                any protocol
              </text>

              {/* sniff chip */}
              <rect x="222" y="112" width="132" height="26" rx="13" fill="rgba(245,185,66,0.1)" stroke="#f5b942" strokeOpacity="0.4" />
              <text x="288" y="129" textAnchor="middle" className="diagram-port" fill="#f5b942">
                first 128 bytes
              </text>

              {/* hop box */}
              <rect className="box-hop diagram-hop" x="368" y="122" width="188" height="162" rx="14" />
              <text x="462" y="182" textAnchor="middle" className="diagram-label" fontSize="26" fill="#f5b942">
                hop
              </text>
              <text x="462" y="210" textAnchor="middle" className="diagram-sub">
                sniff · match · pipe
              </text>
              <text x="462" y="232" textAnchor="middle" className="diagram-sub">
                one process · GC-free
              </text>
              <circle cx="462" cy="262" r="4" fill="#2fd4c4">
                <animate attributeName="opacity" values="1;0.25;1" dur="1.6s" repeatCount="indefinite" />
              </circle>

              {/* backends */}
              {BACKENDS.map((b) => (
                <g key={b.name}>
                  <rect
                    className="box-backend"
                    x="656"
                    y={b.y}
                    width="242"
                    height={BACKEND_H}
                    rx="10"
                    stroke={b.color}
                    strokeOpacity="0.5"
                  />
                  <text x="680" y={b.y + 27} className="diagram-label" fontSize="15" fill={b.color}>
                    {b.name}
                  </text>
                  <text x="680" y={b.y + 48} className="diagram-sub">
                    {b.port}
                  </text>
                </g>
              ))}
            </svg>
          </div>
          <div className="diagram-caption">
            <span>port 8443 · listen 0.0.0.0</span>
            <span>server-first protocols: read the greeting, then forward</span>
            <span>plain listener — no theme, no proxy</span>
          </div>
        </div>

        <div className="chips" aria-label="Supported protocols">
          {['TLS', 'HTTP', 'Redis', 'MySQL', 'PostgreSQL', 'SSH', 'MongoDB', 'RDP', 'VNC'].map((p) => (
            <span className="chip" key={p}>
              {p}
            </span>
          ))}
        </div>
      </div>
    </section>
  )
}
