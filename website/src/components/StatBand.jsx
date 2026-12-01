import Reveal from './Reveal'

const STATS = [
  { num: <>1<span className="accent"> port</span></>, label: 'public listener, one per host' },
  { num: <>9<span className="teal"> protocols</span></>, label: 'ready-made templates shipped' },
  { num: <>21<span className="accent"> cases</span></>, label: 'built-in regression tests' },
  { num: <>0<span className="teal"> allocs</span></>, label: 'per-connection on the data path' },
]

export default function StatBand() {
  return (
    <div className="stat-band">
      <div className="container">
        <div className="stat-grid">
          {STATS.map((s, i) => (
            <Reveal key={i} delay={i}>
              <div className="stat-num">{s.num}</div>
              <div className="stat-label">{s.label}</div>
            </Reveal>
          ))}
        </div>
      </div>
    </div>
  )
}
