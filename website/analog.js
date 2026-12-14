'use strict'

// The instrument uses synthetic samples. The readout and the last column
// always come from the same sample, including after a channel change.
;(() => {
  const device = document.querySelector('.machine')
  const find = selector => device.querySelector(selector)
  const glass = find('.glass')
  const screen = find('.monitor')
  const ctx = screen.getContext('2d')
  const keys = Array.from(device.querySelectorAll('[data-mode]'))
  const title = find('#identity')
  const value = find('#level')
  const unit = find('#unit')
  const panel = find('.detail')
  const pause = find('.motion')
  const light = find('.status i')
  const speed = find('#refresh')
  const dial = find('.knob')
  const root = document.documentElement
  const reduced = matchMedia('(prefers-reduced-motion: reduce)')
  const tr = () => root.lang === 'tr'
  const rates = [500, 1000, 2000, 5000]
  const cols = 52, rows = 15
  const scale = [100, 100, 12, 24]
  const cellW = screen.width / cols, cellH = screen.height / rows
  const clamp = (x, max = 1) => Math.min(max, Math.max(0, x))
  const ease = t => 1 - Math.pow(1 - clamp(t), 3)
  const pulse = (n, phase) => Math.pow(Math.max(0, Math.sin(n * .38 + phase)), 3)

  // Short bursts for CPU and I/O, longer plateaus for memory use.
  function snapshot(n) {
    const cpu = 23 + 11 * Math.sin(n * .7) + 40 * pulse(n, .1) + 19 * Math.random()
    const ram = 59 + 8 * Math.sin(n * .19) + 3.5 * Math.sin(n * .41) + 1.5 * Math.random()
    const disk = .35 + 6 * pulse(n, 2) + 2 * Math.random() + 3 * pulse(n * 1.51, 3)
    const net = 9 + 7 * Math.cos(n * .23) + 4.2 * Math.random() + 2.4 * Math.sin(n * .82)
    return [Math.round(cpu), Math.round(ram), Math.max(.1, Math.round(disk * 10) / 10), Math.max(.1, Math.round(net * 10) / 10)]
  }
  const data = Array.from({length: cols}, (_, n) => snapshot(n - cols + 1))
  data[cols - 1] = [24, 62, 3.6, 18.4]
  let mode = 0, counter = 0, raf = 0, timer = 0
  let paused = reduced.matches, visible = true, running = false
  let current = Array(cols).fill(0)
  let target = []
  let numberFormat
  let lightAnimation
  let interval = rates[+speed.value]

  // Cache the unlit grid and each possible bar. One animation frame then
  // needs only one blit per column, independent of the display density.
  const sprites = document.createElement('canvas')
  sprites.width = (rows + 1) * cellW
  sprites.height = screen.height
  const ink = sprites.getContext('2d')
  for (let height = 0; height <= rows; height++) {
    for (let y = 0; y < rows; y++) {
      ink.fillStyle = y >= height ? '#3a3029' :
        y === height - 1 ? '#ffab6e' : y >= height - 3 ? '#ff792f' : '#ff5718'
      ink.fillRect(height * cellW + 1.35, (rows - 1 - y) * cellH + 1.6, cellW - 2.7, cellH - 3.2)
    }
  }
  function draw(beam = -10) {
    ctx.clearRect(0, 0, screen.width, screen.height)
    current.forEach((v, x) => {
      const level = Math.round(clamp(v) * rows)
      ctx.drawImage(sprites, level * cellW, 0, cellW, screen.height, x * cellW, 0, cellW, screen.height)
    })
    if (beam < -2 || beam > cols + 4) return
    const x = beam * cellW
    const wash = ctx.createLinearGradient(x - 70, 0, x + 28, 0)
    wash.addColorStop(0, '#ff8e1800')
    wash.addColorStop(.7, '#ff9d4045')
    wash.addColorStop(1, '#ff8e1800')
    ctx.fillStyle = wash
    ctx.fillRect(x - 70, 0, 98, screen.height)
  }
  function settle() {
    cancelAnimationFrame(raf)
    current = target.slice()
    draw()
  }
  function paint(kind) {
    cancelAnimationFrame(raf)
    target = data.map(sample => sample[mode] / scale[mode])
    const last = data[cols - 1][mode]
    value.textContent = numberFormat.format(last)
    if (!running || reduced.matches) return settle()
    const source = current.slice()
    const duration = kind === 'start' ? 930 : kind === 'swap' ? 436 : Math.min(355, interval * .55)
    const start = performance.now()
    const sweep = kind === 'swap' || kind === 'start'
    function frame(time) {
      const p = clamp((time - start) / duration)
      const beam = p * (cols + 8) - 3
      for (let j = 0; j < cols; j++) {
        const lag = sweep ? (j / cols) * .55 : 0
        const f = ease((p - lag) / (1 - lag))
        const depth = kind === 'swap' ? .12 * Math.sin(Math.PI * f) : 0
        current[j] = (source[j] + (target[j] - source[j]) * f) * (1 - depth)
      }
      draw(sweep ? beam : -10)
      if (p < 1) raf = requestAnimationFrame(frame)
    }
    raf = requestAnimationFrame(frame)
  }
  function tick() {
    data.shift()
    data.push(snapshot(++counter))
    paint('tick')
    if (!reduced.matches) {
      lightAnimation?.cancel()
      lightAnimation = light.animate(
        [{filter:'brightness(1.5)',transform:'scale(1.18)'},{filter:'brightness(1)',transform:'scale(1)'}],
        {duration:Math.min(430,interval * .72),easing:'ease-out'}
      )
    }
  }
  function sync() {
    clearInterval(timer)
    const wasRunning = running
    running = visible && !paused && !document.hidden && !document.querySelector('dialog[open]')
    if (running) timer = setInterval(tick, interval)
    else {
      if (wasRunning) settle()
      lightAnimation?.cancel()
    }
    root.classList.toggle('paused', paused)
    device.classList.toggle('idle', !running)
    const text = paused ? (tr() ? 'Animasyonu oynat' : 'Play animation') :
      (tr() ? 'Animasyonu duraklat' : 'Pause animation')
    pause.setAttribute('aria-label', text)
    pause.title = text
  }
  function labels() {
    const digits = mode < 2 ? 0 : 1
    numberFormat = new Intl.NumberFormat(root.lang, {minimumFractionDigits:digits,maximumFractionDigits:digits})
    unit.textContent = mode < 2 ? '%' : tr() ? 'MB/sn' : 'MB/s'
    if (mode < 2 && tr()) value.before(unit)
    else value.after(unit)
    title.textContent = keys[mode].textContent.trim()
    const name = tr() ? ['İşlemci','Bellek','Disk','Ağ'][mode] : ['CPU','Memory','Disk','Network'][mode]
    panel.title = tr() ? name+' panelini aç' : 'Open '+name.toLowerCase()+' panel'
  }
  function choose(n, kind) {
    if (kind === 'swap') {
      if (n === mode) return
      // Give the sweep a complete refresh interval before the next tick.
      sync()
    }
    mode = n
    keys.forEach((key, i) => key.setAttribute('aria-pressed', n === i))
    glass.dataset.channel = String(mode)
    panel.dataset.panel = String(mode)
    labels()
    if (!reduced.matches && !paused && kind === 'swap') {
      find('.screen-label').animate(
        [{opacity:.45,transform:'translateY(3px)'},{opacity:1,transform:'translateY(0)'}],
        {duration:255,easing:'ease-out'}
      )
    }
    paint(kind)
  }
  keys.forEach((key, i) => {
    key.addEventListener('click', () => choose(i, 'swap'))
    key.addEventListener('keydown', event => {
      if (!['ArrowLeft','ArrowRight','Home','End'].includes(event.key)) return
      event.preventDefault()
      const index = event.key === 'Home' ? 0 : event.key === 'End' ? 3 :
        (mode + (event.key === 'ArrowRight' ? 1 : 3)) % keys.length
      keys[index].focus()
      choose(index, 'swap')
    })
  })
  pause.addEventListener('click', () => {
    paused = !paused
    sync()
    if (running) tick()
  })
  function tune() {
    const n = +speed.value
    interval = rates[n]
    find('.dialhouse').style.setProperty('--angle', (n * 84 - 126) + 'deg')
    const text = (interval / 1000).toLocaleString(root.lang) + (tr() ? ' sn' : ' s')
    find('.rate output').textContent = text
    speed.setAttribute('aria-valuetext', text)
    sync()
  }
  function setStep(n) {
    const next = clamp(n, 3)
    if (+speed.value === next) return
    speed.value = next
    tune()
    if (running && !reduced.matches) {
      find('.rate output').animate([{color:'#de4814',transform:'translateY(-2px)'},{color:'#141612',transform:'none'}],
        {duration:290,easing:'ease-out'})
    }
  }
  // A rim drag follows the pointer angle. A drag starting near the centre
  // uses horizontal/vertical travel. The native range keeps keyboard support.
  speed.addEventListener('input', tune)
  let drag = null
  function relative(e, rect) {
    const x = e.clientX - rect.left - rect.width / 2
    const y = e.clientY - rect.top - rect.height / 2
    return {radius:Math.hypot(x, y) / rect.width,angle:Math.atan2(x, -y) * 180 / Math.PI}
  }
  speed.addEventListener('pointerdown', e => {
    if (e.button !== 0 || !e.isPrimary) return
    e.preventDefault()
    speed.focus({preventScroll:true})
    speed.setPointerCapture(e.pointerId)
    const box = dial.getBoundingClientRect()
    drag = {id:e.pointerId,x:e.clientX,y:e.clientY,box,initial:+speed.value,
      linear:relative(e,box).radius < .26,moved:false}
    dial.classList.add('dragging')
  })
  speed.addEventListener('pointermove', e => {
    if (!drag || drag.id !== e.pointerId) return
    const dx = e.clientX-drag.x, dy = drag.y-e.clientY
    if (Math.hypot(dx,dy) < 4 && !drag.moved) return
    drag.moved = true
    if (drag.linear) setStep(drag.initial + Math.round((dx + dy) / Math.max(15,drag.box.width * .26)))
    else {
      const pos = relative(e,drag.box)
      if (pos.radius < .14 || Math.abs(pos.angle) > 153) return
      const exact = (pos.angle + 126) / 84
      if (Math.abs(exact - Number(speed.value)) > .54) setStep(Math.round(exact))
    }
  })
  speed.addEventListener('pointerup', e => {
    if (!drag || drag.id !== e.pointerId || drag.moved) return
    const pos = relative(e,drag.box)
    setStep(drag.linear ? (drag.initial + 1) % rates.length : Math.round((pos.angle + 126) / 84))
  })
  speed.addEventListener('lostpointercapture', () => {
    drag = null
    dial.classList.remove('dragging')
  })
  device.addEventListener('pointermove', e => {
    if (!running || reduced.matches || e.pointerType !== 'mouse') return
    const b = device.getBoundingClientRect()
    glass.style.setProperty('--shine', ((e.clientX - b.left)/b.width * 85 - 25) + '%')
  },{passive:true})
  device.addEventListener('pointerleave', () => glass.style.removeProperty('--shine'))
  reduced.addEventListener('change', e => {paused = e.matches;sync()})
  document.addEventListener('visibilitychange', sync)
  document.addEventListener('uilanguage', () => {
    tune()
    choose(mode, 'translate')
  })
  new IntersectionObserver(([entry]) => {visible = entry.isIntersecting;sync()}).observe(device)
  const dialogs = new MutationObserver(sync)
  document.querySelectorAll('dialog').forEach(item => dialogs.observe(item, {attributes:true,attributeFilter:['open']}))
  tune()
  choose(0, 'start')
})()
