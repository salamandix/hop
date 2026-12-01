import { useEffect, useRef, useState } from 'react'

export default function Reveal({ children, className = '', delay = 0 }) {
  const ref = useRef(null)
  const [visible, setVisible] = useState(false)

  useEffect(() => {
    const el = ref.current
    if (!el) return undefined
    const observer = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (entry.isIntersecting) {
            setVisible(true)
            observer.disconnect()
          }
        })
      },
      { threshold: 0.12, rootMargin: '0px 0px -6% 0px' },
    )
    observer.observe(el)
    return () => observer.disconnect()
  }, [])

  const delayClass = delay === 1 ? ' reveal-d1' : delay === 2 ? ' reveal-d2' : delay === 3 ? ' reveal-d3' : ''

  return (
    <div
      ref={ref}
      className={`reveal${delayClass}${className ? ` ${className}` : ''}${visible ? ' in' : ''}`}
    >
      {children}
    </div>
  )
}
