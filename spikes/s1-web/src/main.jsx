import { createRoot } from 'react-dom/client'
import { useEffect, useState } from 'react'

// Sonda usada pelo harness (evaluate_javascript): se o React montou,
// #probe aparece com este texto.
function App() {
  const [ticks, setTicks] = useState(0)
  useEffect(() => {
    // Prova de que o loop de timers/JS roda dentro do WebView.
    const id = setInterval(() => setTicks((t) => t + 1), 100)
    return () => clearInterval(id)
  }, [])

  return (
    <div id="s1-app">
      <h1>S1 — React no Servo</h1>
      <p id="probe">render-ok</p>
      <div className="card">
        <div>
          <strong>flex + border-radius + custom properties</strong>
          <div className="grid-probe" aria-label="grid probe">
            <div /><div /><div />
          </div>
        </div>
        <div>
          ticks: <span id="ticks">{ticks}</span>
        </div>
      </div>
    </div>
  )
}

createRoot(document.getElementById('root')).render(<App />)