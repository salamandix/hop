import { useCallback, useLayoutEffect, useRef, useState } from 'react'
import Reveal from './Reveal'

const REASONS = [
  {
    num: '01',
    title: 'One port, however small the VM',
    body: (
      <>
        Rented containers and slim cloud VMs usually expose exactly one port. That is all you get —
        fine: put hop on it and stack as many services behind it as you like. One listener, every
        protocol.
      </>
    ),
  },
  {
    num: '02',
    title: 'A fleet behind one public IP',
    body: (
      <>
        A crowd of machines behind NAT — a VM cluster, real boxes on a home LAN — sharing a single
        public IP. Number each node with a memorable scheme: with prefix <code>49</code>, everything on{' '}
        <code>192.168.1.33</code> answers at <code>&lt;public-IP&gt;:49033</code>, everything on{' '}
        <code>192.168.1.157</code> at <code>&lt;public-IP&gt;:49157</code>. Only the{' '}
        <code>&lt;public-IP&gt;:49xxx</code> rule needs memorizing.
      </>
    ),
  },
  {
    num: '03',
    title: 'Two worlds, one listener',
    body: (
      <>
        RDP, VNC and SSH for remote management, plus HTTP, databases and message queues as real
        services — at the same time. One port carries both, without a second listener to manage.
      </>
    ),
  },
  {
    num: '04',
    title: 'Server-first protocols that usually fall through',
    body: (
      <>
        MySQL, VNC and RDP speak first and wait for the client — there is no client packet to
        sniff. When a client stays silent, hop connects to the backend, reads the server greeting and
        matches on that instead — then forwards that same connection, so the client sees exactly one
        greeting. Prefix-only multiplexers can only route by the client's first packet.
      </>
    ),
  },
]

export default function WhySection() {
  const gridRef = useRef(null)
  const [cardHeight, setCardHeight] = useState(0)

  // Equal-height cards: measure the tallest card once layout settles and give
  // every card the same min-height, leaving the empty space at the bottom of
  // shorter cards.
  const measure = useCallback(() => {
    const grid = gridRef.current
    if (!grid) return
    let tallest = 0
    grid.querySelectorAll('.card').forEach((el) => {
      tallest = Math.max(tallest, el.offsetHeight)
    })
    setCardHeight((prev) => (prev === tallest ? prev : tallest))
  }, [])

  useLayoutEffect(() => {
    measure()
    window.addEventListener('resize', measure)
    const observer =
      typeof ResizeObserver !== 'undefined' && gridRef.current ? new ResizeObserver(measure) : null
    if (observer && gridRef.current) observer.observe(gridRef.current)
    // Fonts arriving late change line heights — re-measure once they settle.
    if (document.fonts?.ready) document.fonts.ready.then(measure).catch(() => {})
    return () => {
      window.removeEventListener('resize', measure)
      if (observer) observer.disconnect()
    }
  }, [measure])

  return (
    <section id="why">
      <div className="container">
        <Reveal>
          <div className="section-head">
            <div className="eyebrow">why you'd want this</div>
            <h2>
              Built for the hosts that <span className="accent">can't afford a second port</span>
            </h2>
            <p className="section-sub">
              A single TCP listener that turns one scarce port into an entire service roster.
            </p>
          </div>
        </Reveal>
        <div className="card-grid" ref={gridRef}>
          {REASONS.map((r, i) => (
            <Reveal key={r.num} delay={i % 2}>
              <div className="card" style={cardHeight ? { minHeight: `${cardHeight}px` } : undefined}>
                <div className="card-num">— {r.num}</div>
                <h3>{r.title}</h3>
                <p>{r.body}</p>
              </div>
            </Reveal>
          ))}
        </div>
      </div>
    </section>
  )
}
