import Nav from './components/Nav'
import Hero from './components/Hero'
import StatBand from './components/StatBand'
import WhySection from './components/WhySection'
import HowItWorks from './components/HowItWorks'
import QuickStart from './components/QuickStart'
import ConfigSection from './components/ConfigSection'
import AgentSection from './components/AgentSection'
import Readiness from './components/Readiness'
import NoteSection from './components/NoteSection'
import Footer from './components/Footer'

export default function App() {
  return (
    <>
      <div className="bg-grid" aria-hidden="true">
        <span className="aurora aurora-1" />
        <span className="aurora aurora-2" />
        <span className="aurora aurora-3" />
      </div>
      <Nav />
      <main>
        <Hero />
        <div className="marquee" aria-hidden="true">
          <div className="marquee-track">
            {[0, 1].map((dup) => (
              <div className="marquee-group" key={dup}>
                {['TLS', 'HTTP', 'Redis', 'MySQL', 'PostgreSQL', 'SSH', 'MongoDB', 'RDP', 'VNC', 'SSL', 'TCP', 'GC-free'].map((t) => (
                  <span key={`${dup}-${t}`} className="marquee-item">
                    {t} <i>◆</i>
                  </span>
                ))}
              </div>
            ))}
          </div>
        </div>
        <StatBand />
        <WhySection />
        <HowItWorks />
        <QuickStart />
        <ConfigSection />
        <AgentSection />
        <Readiness />
        <NoteSection />
      </main>
      <Footer />
    </>
  )
}
