import { createRoot } from 'react-dom/client'
import { useEffect, useRef, useState } from 'react'

// ---------------------------------------------------------------------------
// S1 — matriz de suporte CSS/JS (SPEC seção 11, linha S1).
// Cada seção monta um probe e registra o resultado em window.__s1Matrix.
// Status por item: OK | PARCIAL | FALHA (com detalhe). O harness lê a matriz
// via evaluate_javascript("JSON.stringify(window.__s1Matrix)").
// ---------------------------------------------------------------------------

const results = []
function record(feature, status, detail) {
  results.push({ feature, status, detail })
  window.__s1Matrix = results
}

function useMatrixRunner(fn) {
  const done = useRef(false)
  useEffect(() => {
    if (done.current) return
    done.current = true
    // Deixa o layout assentar antes de medir.
    const id = requestAnimationFrame(() => fn())
    return () => cancelAnimationFrame(id)
  }, [fn])
}

function GridProbe() {
  const ref = useRef(null)
  useMatrixRunner(() => {
    const el = ref.current
    const cs = getComputedStyle(el)
    const kids = [...el.children]
    // Grid de 3 colunas: filhos 0..2 na mesma linha (offsetTop igual),
    // filho 3 em outra linha.
    const sameRow = kids[0].offsetTop === kids[1].offsetTop && kids[1].offsetTop === kids[2].offsetTop
    const secondRow = kids[3] ? kids[3].offsetTop > kids[0].offsetTop : false
    const ok = cs.display === 'grid' && sameRow && secondRow
    record('grid', ok ? 'OK' : 'FALHA', `display=${cs.display} sameRow=${sameRow} secondRow=${secondRow}`)
  })
  return (
    <section>
      <h2>grid</h2>
      <div ref={ref} className="probe grid-probe">
        <div /><div /><div /><div />
      </div>
    </section>
  )
}

function FlexProbe() {
  const ref = useRef(null)
  useMatrixRunner(() => {
    const el = ref.current
    const cs = getComputedStyle(el)
    const kids = [...el.children]
    const row = kids[0].offsetTop === kids[1].offsetTop
    // offsetRight não é confiável aqui (NaN); getBoundingClientRect é o
    // caminho padrão do layout.
    const gap = kids[1].getBoundingClientRect().left - kids[0].getBoundingClientRect().right
    const ok = cs.display === 'flex' && row && gap >= 8
    record('flex', ok ? 'OK' : 'FALHA', `display=${cs.display} row=${row} gap=${gap}`)
  })
  return (
    <section>
      <h2>flex</h2>
      <div ref={ref} className="probe flex-probe">
        <span>A</span><span>B</span>
      </div>
    </section>
  )
}

function CustomPropsProbe() {
  const ref = useRef(null)
  useMatrixRunner(() => {
    const cs = getComputedStyle(ref.current)
    // --s1-accent: #3584e4 => rgb(53, 132, 228)
    const ok = cs.color === 'rgb(53, 132, 228)'
    record('custom-properties', ok ? 'OK' : 'FALHA', `color=${cs.color}`)
  })
  return (
    <section>
      <h2>custom properties</h2>
      <div ref={ref} className="probe cp-probe">var(--s1-accent)</div>
    </section>
  )
}

function TransformProbe() {
  const ref = useRef(null)
  useMatrixRunner(() => {
    const cs = getComputedStyle(ref.current)
    const ok = cs.transform !== 'none' && cs.transform.startsWith('matrix')
    record('transform', ok ? 'OK' : 'FALHA', `transform=${cs.transform}`)
  })
  return (
    <section>
      <h2>transform</h2>
      <div ref={ref} className="probe tr-probe">transform</div>
    </section>
  )
}

function OpacityProbe() {
  const ref = useRef(null)
  useMatrixRunner(() => {
    const cs = getComputedStyle(ref.current)
    const ok = cs.opacity === '0.5'
    record('opacity', ok ? 'OK' : 'FALHA', `opacity=${cs.opacity}`)
  })
  return (
    <section>
      <h2>opacity</h2>
      <div ref={ref} className="probe op-probe">opacity</div>
    </section>
  )
}

function BorderRadiusProbe() {
  const ref = useRef(null)
  useMatrixRunner(() => {
    const cs = getComputedStyle(ref.current)
    const ok = cs.borderRadius === '12px'
    record('border-radius', ok ? 'OK' : 'FALHA', `border-radius=${cs.borderRadius}`)
  })
  return (
    <section>
      <h2>border-radius</h2>
      <div ref={ref} className="probe br-probe">radius</div>
    </section>
  )
}

function BackdropFilterProbe() {
  const ref = useRef(null)
  useMatrixRunner(() => {
    const cs = getComputedStyle(ref.current)
    const v = cs.backdropFilter || cs.webkitBackdropFilter || ''
    // Suporte parcial é aceito como PARCIAL: a propriedade existir computada
    // como 'none' indica que o parser conhecia a propriedade mas não renderiza.
    const ok = v.includes('blur')
    record('backdrop-filter', ok ? 'OK' : 'PARCIAL', `backdrop-filter=${v || '(ausente)'}`)
  })
  return (
    <section>
      <h2>backdrop-filter</h2>
      <div ref={ref} className="probe bf-probe">backdrop</div>
    </section>
  )
}

function AnimationProbe() {
  const ref = useRef(null)
  const [frame, setFrame] = useState(null)
  useEffect(() => {
    let raf1, raf2
    raf1 = requestAnimationFrame(() => {
      const cs1 = getComputedStyle(ref.current)
      raf2 = requestAnimationFrame(() => {
        const cs2 = getComputedStyle(ref.current)
        const anims = ref.current.getAnimations ? ref.current.getAnimations().length : -1
        setFrame({ first: cs1.transform, second: cs2.transform, anims })
      })
    })
    return () => { cancelAnimationFrame(raf1); cancelAnimationFrame(raf2) }
  }, [])
  useEffect(() => {
    if (frame === null) return
    // Animação CSS rodando: transform muda entre frames (ou getAnimations > 0).
    const changed = frame.first !== frame.second
    record('animations', changed || frame.anims > 0 ? 'OK' : 'FALHA',
      `first=${frame.first} second=${frame.second} getAnimations=${frame.anims}`)
  }, [frame])
  return (
    <section>
      <h2>animations</h2>
      <div ref={ref} className="probe anim-probe">anim</div>
    </section>
  )
}

function FontsProbe() {
  const ref = useRef(null)
  useMatrixRunner(() => {
    const el = ref.current
    const cs = getComputedStyle(el)
    const rect = el.getBoundingClientRect()
    const fontsApi = !!(document.fonts && document.fonts.check)
    const sansOk = fontsApi ? document.fonts.check('16px sans-serif') : false
    const rendered = rect.width > 0 && rect.height > 0
    const ok = rendered && sansOk && cs.fontFamily.toLowerCase().includes('sans')
    record('fontes', ok ? 'OK' : 'PARCIAL',
      `family=${cs.fontFamily} size=${Math.round(rect.width)}x${Math.round(rect.height)} document.fonts=${fontsApi} check(sans)=${sansOk}`)
  })
  return (
    <section>
      <h2>fontes</h2>
      <div ref={ref} className="probe font-probe">Texto renderizado — ABCabc0123 ãõç</div>
    </section>
  )
}

function ResizeObserverProbe() {
  const ref = useRef(null)
  const [fired, setFired] = useState(null)
  useEffect(() => {
    if (typeof ResizeObserver === 'undefined') {
      record('ResizeObserver', 'FALHA', 'ResizeObserver indefinido')
      return
    }
    let calls = 0
    const ro = new ResizeObserver((entries) => {
      calls += 1
      if (calls === 1 && entries[0]) {
        setFired({ width: entries[0].contentRect.width })
      }
    })
    ro.observe(ref.current)
    // Redimensiona programaticamente para disparar o callback.
    setTimeout(() => { ref.current.style.width = '320px' }, 50)
    const t = setTimeout(() => {
      if (calls === 0) record('ResizeObserver', 'FALHA', 'callback nunca disparou')
      ro.disconnect()
    }, 2000)
    return () => { ro.disconnect(); clearTimeout(t) }
  }, [])
  useEffect(() => {
    if (fired !== null) record('ResizeObserver', 'OK', `contentRect.width=${Math.round(fired.width)}`)
  }, [fired])
  return (
    <section>
      <h2>ResizeObserver</h2>
      <div ref={ref} className="probe ro-probe">resize-me</div>
    </section>
  )
}

// Mantém os probes mínimos da v1 (harness lê #probe/#ticks).
function App() {
  const [ticks, setTicks] = useState(0)
  useEffect(() => {
    const id = setInterval(() => setTicks((t) => t + 1), 100)
    return () => clearInterval(id)
  }, [])
  return (
    <div id="s1-app">
      <h1>S1 — React no Servo</h1>
      <p id="probe">render-ok</p>
      <p>ticks: <span id="ticks">{ticks}</span></p>
      <label>
        busca (IME): <input id="search" type="text" placeholder="digite via IME" />
      </label>
      <GridProbe />
      <FlexProbe />
      <CustomPropsProbe />
      <TransformProbe />
      <OpacityProbe />
      <BorderRadiusProbe />
      <BackdropFilterProbe />
      <AnimationProbe />
      <FontsProbe />
      <ResizeObserverProbe />
    </div>
  )
}

createRoot(document.getElementById('root')).render(<App />)