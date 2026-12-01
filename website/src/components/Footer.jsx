import Logo from './Logo'

export default function Footer() {
  return (
    <footer className="footer">
      <div className="container">
        <div className="footer-inner">
          <div className="footer-brand">
            <a href="#top" className="brand">
              <span className="brand-mark">
                <Logo size={22} />
              </span>
              <span className="brand-name">
                hop<em>.</em>
              </span>
            </a>
            <p>
              High Occupancy Ports — one TCP port, every protocol. Built in Rust, GC-free on the
              forwarding path, fit for personal and small-team production use.
            </p>
          </div>

          <div className="footer-links">
            <div className="footer-col">
              <h5>Project</h5>
              <ul>
                <li><a href="#why">Why hop</a></li>
                <li><a href="#how">How it works</a></li>
                <li><a href="#quickstart">Quick start</a></li>
                <li><a href="#config">Config</a></li>
                <li>
                  <a href="https://github.com/salamandix/hop" target="_blank" rel="noopener noreferrer">
                    GitHub ↗
                  </a>
                </li>
              </ul>
            </div>
            <div className="footer-col">
              <h5>Resources</h5>
              <ul>
                <li><a href="#agent">Agent skill</a></li>
                <li><a href="#readiness">Readiness</a></li>
                <li><a href="#more">Templates</a></li>
              </ul>
            </div>
          </div>
        </div>

        <div className="footer-bottom">
          <span>hop — high occupancy ports</span>
          <span>one port · every protocol · a handful of lines of YAML</span>
        </div>
      </div>
    </footer>
  )
}
