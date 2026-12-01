import { useState } from 'react'

function highlightBashLine(line, key) {
  if (line.trim().startsWith('#')) {
    return (
      <span key={key} className="tok-c">
        {line}
      </span>
    )
  }
  const re = /("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')|(--?[a-zA-Z][\w-]*)/g
  const nodes = []
  let last = 0
  let m
  let i = 0
  while ((m = re.exec(line))) {
    if (m.index > last) nodes.push(line.slice(last, m.index))
    if (m[1]) {
      nodes.push(
        <span key={`${key}-${i}`} className="tok-s">
          {m[1]}
        </span>,
      )
    } else if (m[2]) {
      nodes.push(
        <span key={`${key}-${i}`} className="tok-f">
          {m[2]}
        </span>,
      )
    }
    i += 1
    last = m.index + m[0].length
  }
  if (last < line.length) nodes.push(line.slice(last))
  return <span key={key}>{nodes}</span>
}

function highlightYamlLine(line, key) {
  const hashIdx = line.indexOf('#')
  const code = hashIdx === -1 ? line : line.slice(0, hashIdx)
  const comment = hashIdx === -1 ? '' : line.slice(hashIdx)

  const re = /("[^"]*"|'[^']*')|(^\s*[\w.-]+(?=\s*:))|(\b\d+(?:\.\d+)?\b)|(\b(?:true|false|null)\b)/g
  const nodes = []
  let last = 0
  let m
  let i = 0
  while ((m = re.exec(code))) {
    if (m.index > last) nodes.push(code.slice(last, m.index))
    if (m[1]) {
      nodes.push(
        <span key={`${key}-${i}`} className="tok-s">
          {m[1]}
        </span>,
      )
    } else if (m[2]) {
      nodes.push(
        <span key={`${key}-${i}`} className="tok-k">
          {m[2]}
        </span>,
      )
    } else if (m[3]) {
      nodes.push(
        <span key={`${key}-${i}`} className="tok-n">
          {m[3]}
        </span>,
      )
    } else if (m[4]) {
      nodes.push(
        <span key={`${key}-${i}`} className="tok-n">
          {m[4]}
        </span>,
      )
    }
    i += 1
    last = m.index + m[0].length
  }
  if (last < code.length) nodes.push(code.slice(last))
  if (comment) {
    nodes.push(
      <span key={`${key}-c`} className="tok-c">
        {comment}
      </span>,
    )
  }
  return <span key={key}>{nodes}</span>
}

export default function CodeBlock({ code, lang = 'bash', title = null }) {
  const [copied, setCopied] = useState(false)

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(code.trim())
      setCopied(true)
      setTimeout(() => setCopied(false), 1800)
    } catch {
      setCopied(false)
    }
  }

  const highlight = lang === 'yaml' ? highlightYamlLine : highlightBashLine

  return (
    <div className="codeblock">
      <div className="codeblock-head">
        <span className="codeblock-lang">{title ?? lang}</span>
        <button className={`codeblock-copy${copied ? ' copied' : ''}`} onClick={copy} aria-label="Copy code">
          {copied ? '✓ copied' : '⧉ copy'}
        </button>
      </div>
      <pre>
        <code>
          {code.trim().split('\n').map((line, i) => (
            <span key={i} className="ln">
              {highlight(line, i) || ' '}
            </span>
          ))}
        </code>
      </pre>
    </div>
  )
}
