import './style.css'
import { gsap } from 'gsap'
import { ScrollTrigger } from 'gsap/ScrollTrigger'

gsap.registerPlugin(ScrollTrigger);


const REPO = 'jacquesh82/jot'

// Short install URL — convention `<domain>/install.sh` (cf. bun.sh, deno.land, rustup.rs).
// The site is served from jot.mindlog.today; the script detects OS/arch and downloads
// the matching GitHub release asset.
const PROMPTS = { unix: '$', windows: '>' }

let currentOs = 'unix'
let currentComponent = 'cli'

function buildCommand(os, component) {
  if (os === 'unix') {
    const base = 'curl -fsSL jot.mindlog.today/install.sh | sh'
    return component === 'cli' ? base : `${base} -s -- --component ${component}`
  }
  const base = 'irm jot.mindlog.today/install.ps1 | iex'
  return component === 'cli' ? base : `$env:JOT_COMPONENT='${component}'; ${base}`
}

const COMMANDS = new Proxy({}, { get: (_, os) => buildCommand(os, currentComponent) })
const cmdEl = document.querySelector('.install-text')
const promptEl = document.getElementById('installPrompt')

// Always show the command immediately — the GSAP typewriter (further down) only
// runs when the user has no reduced-motion preference, so this guarantees the
// command is visible on every machine.
if (cmdEl) cmdEl.textContent = COMMANDS[currentOs]

// ── Nav scroll border ────────────────────────────────────────────────────────
window.addEventListener('scroll', () => {
  document.querySelector('.nav').classList.toggle('scrolled', window.scrollY > 20)
}, { passive: true })

// ── OS tabs ──────────────────────────────────────────────────────────────────
const osTabs = document.querySelectorAll('.install-tab[data-os]')
osTabs.forEach((tab) => {
  tab.addEventListener('click', () => {
    const os = tab.dataset.os
    if (os === currentOs) return
    currentOs = os
    osTabs.forEach((t) => {
      const active = t === tab
      t.classList.toggle('active', active)
      t.setAttribute('aria-selected', String(active))
    })
    promptEl.textContent = PROMPTS[os]
    typeCommand(COMMANDS[os], 0.6)
  })
})

// ── Component tabs (cli / server / mcp / all) ────────────────────────────────
const compTabs = document.querySelectorAll('.install-tab[data-component]')
compTabs.forEach((tab) => {
  tab.addEventListener('click', () => {
    const comp = tab.dataset.component
    if (comp === currentComponent) return
    currentComponent = comp
    compTabs.forEach((t) => {
      const active = t === tab
      t.classList.toggle('active', active)
      t.setAttribute('aria-selected', String(active))
    })
    typeCommand(COMMANDS[currentOs], 0.5)
  })
})

// ── Copy button ──────────────────────────────────────────────────────────────
const copyBtn = document.getElementById('copyBtn')
const toast = document.getElementById('toast')

copyBtn.addEventListener('click', () => {
  navigator.clipboard.writeText(COMMANDS[currentOs]).then(() => {
    copyBtn.classList.add('copied')
    copyBtn.querySelector('.copy-label').textContent = 'copied'
    toast.textContent = '✓ copied to clipboard'
    toast.classList.add('visible')
    setTimeout(() => {
      copyBtn.classList.remove('copied')
      copyBtn.querySelector('.copy-label').textContent = 'copy'
      toast.classList.remove('visible')
    }, 1600)
  })
})

// ── Typewriter helper ────────────────────────────────────────────────────────
function typeCommand(text, duration = 0.9, delay = 0) {
  gsap.killTweensOf(cmdEl)
  cmdEl.textContent = ''
  const chars = text.split('')
  const state = { i: 0 }
  return gsap.to(state, {
    i: chars.length,
    duration,
    ease: 'none',
    delay,
    onUpdate: () => {
      cmdEl.textContent = chars.slice(0, Math.floor(state.i)).join('')
    },
  })
}

// ── Live GitHub release info ─────────────────────────────────────────────────
function fmtSize(bytes) {
  if (!bytes) return '—'
  if (bytes >= 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${bytes} B`
}

function fmtDate(iso) {
  if (!iso) return '—'
  return new Date(iso).toISOString().slice(0, 10)
}

async function loadReleaseInfo() {
  try {
    const res = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
      headers: { 'Accept': 'application/vnd.github+json' },
    })
    if (!res.ok) throw new Error(`HTTP ${res.status}`)
    const data = await res.json()

    const verEl = document.querySelector('[data-stat="version"]')
    if (verEl) verEl.textContent = data.tag_name || '—'

    const dateEl = document.querySelector('[data-stat="released"]')
    if (dateEl) dateEl.textContent = fmtDate(data.published_at)

    const platformsEl = document.querySelector('[data-stat="platforms"]')
    if (platformsEl) platformsEl.textContent = String((data.assets || []).length)

  } catch (err) {
    console.warn('GitHub release fetch failed:', err)
    document.querySelectorAll('[data-stat]').forEach((el) => {
      if (el.textContent === '…') el.textContent = '—'
    })
  }
}

// Resolve sizes for the locally-hosted /downloads/<asset> files via HEAD.
async function loadLocalSizes() {
  const cards = document.querySelectorAll('[data-asset]')
  const platformsEl = document.querySelector('[data-stat="platforms"]')
  if (platformsEl && platformsEl.textContent === '…') platformsEl.textContent = String(cards.length)
  await Promise.all(
    [...cards].map(async (card) => {
      const sizeEl = card.querySelector('[data-size]')
      try {
        const res = await fetch(card.href, { method: 'HEAD' })
        const len = res.headers.get('content-length')
        if (sizeEl && len) sizeEl.textContent = fmtSize(Number(len))
        else if (sizeEl) sizeEl.textContent = '—'
      } catch {
        if (sizeEl) sizeEl.textContent = '—'
      }
    })
  )
}

loadReleaseInfo()
loadLocalSizes()

// ── GSAP — Terminal Brutaliste animations ────────────────────────────────────

gsap.matchMedia().add('(prefers-reduced-motion: no-preference)', () => {
  // 1. Hero typewriter
  typeCommand(COMMANDS[currentOs], 1.4, 0.35)

  // 2. Hero static reveal
  gsap.from('.hero-eyebrow', { opacity: 0, y: 12, duration: 0.6, ease: 'power3.out' })
  gsap.from('.hero-tags', { opacity: 0, y: 8, duration: 0.5, delay: 0.15, ease: 'power3.out' })
  gsap.from('.install-tabs', { opacity: 0, y: 8, duration: 0.5, delay: 0.2, ease: 'power3.out' })
  gsap.from('.hero-install', { opacity: 0, y: 8, duration: 0.5, delay: 0.25, ease: 'power3.out' })
  gsap.from('.hero-hint', { opacity: 0, duration: 0.5, delay: 1.85, ease: 'power2.out' })
  gsap.from('.clients li', {
    opacity: 0,
    y: 8,
    duration: 0.45,
    stagger: 0.06,
    delay: 2.0,
    ease: 'power2.out',
  })

  // 3. Stat-bar reveal
  gsap.from('.hero-stats li', {
    opacity: 0,
    x: -4,
    duration: 0.4,
    stagger: 0.08,
    delay: 1.9,
    ease: 'power2.out',
  })

  // 4. Grid lines draw
  gsap.utils.toArray('hr.rule').forEach((rule) => {
    gsap.from(rule, {
      scaleX: 0,
      duration: 0.7,
      ease: 'power4.inOut',
      scrollTrigger: { trigger: rule, start: 'top 92%', once: true },
    })
  })

  // 5. Platform cards stagger
  gsap.from('.platform-card', {
    opacity: 0,
    y: 24,
    duration: 0.6,
    stagger: 0.1,
    ease: 'power3.out',
    scrollTrigger: { trigger: '.platforms-grid', start: 'top 80%', once: true },
  })

  gsap.from('.section-head', {
    opacity: 0,
    y: 12,
    duration: 0.6,
    ease: 'power2.out',
    scrollTrigger: { trigger: '.section-head', start: 'top 85%', once: true },
  })
})

gsap.matchMedia().add('(prefers-reduced-motion: reduce)', () => {
  cmdEl.textContent = COMMANDS[currentOs]
})
