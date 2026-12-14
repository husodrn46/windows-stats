'use strict'

;(() => {
  const one = (s, base = document) => base.querySelector(s)
  const all = (s, base = document) => [...base.querySelectorAll(s)]
  const root = document.documentElement
  const language = one('.language')
  const reduced = matchMedia('(prefers-reduced-motion: reduce)')
  const tr = (a, b) => root.lang === 'tr' ? a : b
  const press = (list, active) => list.forEach((el, k) => el.setAttribute('aria-pressed', k === active))
  const images = ['popup-cpu','popup-mem','popup-disk','popup-net']
  const viewer = one('.viewer')
  const downloads = one('.get-dialog')
  const summary = {
    'popup-cpu':['İşlemci','CPU','Çekirdek yükünü ve en çok işlemci kullanan programları karşılaştır.','Compare per-core load and the most CPU-intensive processes.'],
    'popup-mem':['Bellek','Memory','Bellek modüllerini ve programların ne kadar RAM kullandığını gör.','See your memory modules and how much RAM each process uses.'],
    'popup-disk':['Disk','Disk','Sürücülerin okuma ve yazma hızlarını, boş alanlarını kontrol et.','Check read and write speeds and free space on your drives.'],
    'popup-net':['Ağ','Network','Bağlantı hızını, ağ bağdaştırıcılarını ve internet kesintilerini incele.','Check connection speeds, network adapters and internet outages.'],
    'settings-1':['Görünüm','Appearance'],
    'settings-4':['Bildirimler','Notifications'],
    'settings-5':['Yerel yapay zekâ','Local AI'],
    strip:['Görev çubuğu','Taskbar']
  }

  function revealImage(el, dir) {
    if (reduced.matches) return
    el.getAnimations().forEach(a => a.cancel())
    el.animate([{opacity:.25,transform:'translateX(' + dir*10 + 'px)'},{opacity:1,transform:'none'}],
      {duration:230,easing:'ease-out'})
  }
  const zoom = one('.zoom', viewer)
  const viewport = one('.zoom-area',viewer)
  function resizePreview(large, x = 0, y = 0) {
    zoom.setAttribute('aria-pressed',large)
    viewport.scrollLeft = large ? x * zoom.offsetWidth - viewport.clientWidth / 2 : 0
    viewport.scrollTop = large ? y * zoom.offsetHeight - viewport.clientHeight / 2 : 0
  }
  zoom.addEventListener('click',e => {
    const box = zoom.getBoundingClientRect()
    resizePreview(zoom.getAttribute('aria-pressed') !== 'true',
      e.detail ? (e.clientX-box.left)/box.width : .5, e.detail ? (e.clientY-box.top)/box.height : .5)
  })
  let panelIndex = -1
  function openImage(src) {
    resizePreview(false)
    const n = images.indexOf(src)
    const item = summary[src]
    const name = tr(item[0],item[1])
    one('strong',viewer).textContent = name+' · Windows Stats'
    const img = one('img',viewer)
    img.alt = name + tr(' ekran görüntüsü',' screenshot (Turkish)')
    img.src = './assets/'+src+'.png'
    viewer.classList.toggle('panelview',n >= 0)
    viewer.classList.toggle('stripview',src === 'strip')
    one('.rail',viewer).hidden = n < 0
    one('p',viewer).textContent = n >= 0 ? tr(item[2],item[3]) :
      tr('Uygulama ekran görüntüsü','App screenshot · Turkish interface')
    press(all('.rail button',viewer),n)
    if (!viewer.open) {viewer.showModal();viewer.scrollTop = 0}
    else if (n !== panelIndex) revealImage(img, Math.sign(n-panelIndex))
    panelIndex = n
  }
  all('[data-panel]').forEach(el => el.addEventListener('click', () => openImage(images[Number(el.dataset.panel)])))
  all('[data-full]').forEach(el => el.addEventListener('click', () => openImage(el.dataset.full)))
  viewer.addEventListener('keydown',e => {
    if (panelIndex < 0 || !['ArrowLeft','ArrowRight'].includes(e.key)) return
    e.preventDefault()
    openImage(images[(panelIndex+(e.key==='ArrowRight'?1:3))%4])
    one('.rail [aria-pressed="true"]',viewer).focus({preventScroll:true})
  })
  all('dialog').forEach(d => {
    one('[data-close]',d).addEventListener('click', () => d.close())
    d.addEventListener('click',e => {
      if (e.target !== d) return
      const r = d.getBoundingClientRect()
      if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) d.close()
    })
  })

  const toggle = one('.hamb')
  const links = one('#links')
  function menu(on) {
    toggle.setAttribute('aria-expanded',on)
    links.classList.toggle('open',on)
  }
  toggle.addEventListener('click',e => {
    const open = !links.classList.contains('open')
    menu(open)
    if (open && e.detail === 0) one('a', links).focus()
  })
  links.addEventListener('click',e => {if (e.target.closest('a')) menu(false)})
  for (const kind of ['click','focusin']) {
    document.addEventListener(kind,e => {
      if (!toggle.contains(e.target) && !links.contains(e.target)) menu(false)
    })
  }
  document.addEventListener('keydown',e => {
    if (e.key === 'Escape' && links.classList.contains('open')) {
      menu(false)
      toggle.focus()
    }
  })
  matchMedia('(max-width:900px)').addEventListener('change',()=>menu(false))

  // On a phone the selected panel belongs next to its description.
  const narrow = matchMedia('(max-width:799px)')
  const gallery = one('.frames')
  const chapters = all('[data-feature]')
  const frames = all('.frame')
  let selected = 0
  function placeGallery() {
    if (!narrow.matches) {
      one('.exhibit').append(gallery)
      gallery.hidden = false
    } else if (selected < 0) {
      gallery.hidden = true
    } else {
      chapters[selected].closest('.chapter').append(gallery)
      gallery.hidden = false
    }
  }
  narrow.addEventListener('change', placeGallery)
  placeGallery()
  chapters.forEach((button,k) => {
    button.addEventListener('click', () => {
      const before = button.getBoundingClientRect().top
      selected = selected === k ? -1 : k
      chapters.forEach((el,i) => {
        el.setAttribute('aria-expanded', selected === i)
        one('#desc-'+i).hidden = selected !== i
        if (selected >= 0) frames[i].hidden = selected !== i
      })
      placeGallery()
      if (narrow.matches) {
        const after = button.getBoundingClientRect().top
        if (after < 0 || before > innerHeight * .44 || after > innerHeight * .44) {
          button.scrollIntoView({block:'start',behavior:reduced.matches?'instant':'smooth'})
        }
      }
    })
  })
  let currentPicture = 0
  const pictures = all('[data-picture]')
  function picture(k) {
    const name = tr(...summary[images[k]])
    const trigger = one('.f0 [data-full]')
    const img = one('img',trigger)
    press(pictures,k)
    trigger.dataset.full = images[k]
    trigger.setAttribute('aria-label',tr(name+' panelini büyüt','Enlarge '+name+' panel'))
    img.alt = name + tr(' paneli',' panel')
    if (currentPicture === k) return
    img.src = './assets/'+images[k]+'.png'
    img.width = 652
    img.height = [397,325,377,380][k]
    revealImage(img, Math.sign(k-currentPicture))
    currentPicture = k
  }
  pictures.forEach((el,k) => el.addEventListener('click', () => picture(k)))

  const tabs = all('[data-install]')
  function switchMethod(k) {
    press(tabs,k)
    one('.installer').dataset.method = tabs[k].dataset.install
    one('[data-zip]').hidden = k === 1
    one('[data-package]').hidden = k !== 1
  }
  tabs.forEach((el,k) => el.addEventListener('click', () => switchMethod(k)))
  one('[data-winget]').addEventListener('click',e => {
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return
    switchMethod(1)
    tabs[1].focus({preventScroll:true})
  })
  const copyButton = one('[data-copy]')
  let timer
  function resetCopy() {
    clearTimeout(timer)
    one('.copied').textContent = ''
    copyButton.classList.remove('ok')
  }
  copyButton.addEventListener('click', async () => {
    const code = one('.shell code')
    resetCopy()
    let copied = false
    try {
      await navigator.clipboard.writeText(code.textContent)
      copied = true
    } catch {
      const selection = window.getSelection()
      selection.selectAllChildren(code)
      try { copied = document.execCommand('copy') } catch { /* Text stays selected. */ }
      if (copied) selection.removeAllRanges()
    }
    copyButton.classList.toggle('ok',copied)
    one('.copied').textContent = copied ? tr('Komut kopyalandı.','Command copied.') :
      tr('Komut seçildi. Kopyalamak için Ctrl + C kullan.','Command selected. Press Ctrl + C to copy.')
    timer = setTimeout(resetCopy,3000)
  })

  // Contact GitHub only when asked to download. Keep the last verified
  // release usable if the request times out or a release has no x64 ZIP.
  let pending = null, checked = false
  async function checkRelease() {
    const response = await fetch('https://api.github.com/repos/husodrn46/windows-stats/releases/latest',
      {signal:AbortSignal.timeout(4500),credentials:'omit',referrerPolicy:'no-referrer'})
    if (!response.ok) return
    const rel = await response.json()
    if (rel.draft || rel.prerelease || !/^v\d+\.\d+\.\d+$/.test(rel.tag_name)) return
    // A stale response must not roll the verified version back.
    const base = one('.version').textContent.trim().slice(1).split('.').map(Number)
    const candidate = rel.tag_name.slice(1).split('.').map(Number)
    const changed = candidate.findIndex((v,i) => v !== base[i])
    if (changed >= 0 && candidate[changed] < base[changed]) return
    const file = 'WindowsStats-'+rel.tag_name.slice(1)+'-x64.zip'
    const url = 'https://github.com/husodrn46/windows-stats/releases/download/'+rel.tag_name+'/'+file
    if (!rel.assets?.some(a => a.name === file && a.browser_download_url === url)) return
    one('.zip-link').href = url
    one('.zip-link span').textContent = file
    one('.version').textContent = rel.tag_name
    checked = true
  }
  all('[data-download]').forEach(el => el.addEventListener('click',e => {
    if (e.shiftKey || e.metaKey || e.ctrlKey || e.altKey) return
    e.preventDefault()
    downloads.showModal()
    if (!checked && !pending) {
      pending = checkRelease().catch(() => {}).finally(() => {pending = null})
    }
  }))

  // Retain original values so repeated language switches are lossless.
  const translations = []
  for (const [selector,field,key] of [['[data-en]',null,'en'],['[data-label]','aria-label','label'],['[data-alt]','alt','alt']]) {
    all(selector).forEach(el => {
      const words = [field ? el.getAttribute(field) : el.textContent, el.dataset[key]]
      translations.push(() => {
        if (field) el.setAttribute(field,tr(...words))
        else el.textContent = tr(...words)
      })
    })
  }
  const description = one('meta[name="description"]')
  const defaultDescription = description.content
  function setLanguage(en) {
    description.content = en ? description.dataset.description : defaultDescription
    root.lang = en ? 'en' : 'tr'
    translations.forEach(fn => fn())
    one('span',language).textContent = tr('EN','TR')
    language.lang = tr('en','tr')
    language.title = language.getAttribute('aria-label')
    document.title = 'Windows Stats — '+tr('Görev çubuğunda sistem takibi','System monitoring in your taskbar')
    one('link[rel="canonical"]').href = one('[hreflang="'+root.lang+'"]').href
    picture(currentPicture)
    resetCopy()
    document.dispatchEvent(new Event('uilanguage'))
  }
  const urlLanguage = () => new URL(location.href).searchParams.get('lang') === 'en'
  setLanguage(urlLanguage())
  language.addEventListener('click', () => {
    const en = root.lang === 'tr'
    setLanguage(en)
    const u = new URL(location.href)
    if (en) u.searchParams.set('lang','en')
    else u.searchParams.delete('lang')
    if (location.protocol.startsWith('http')) history.replaceState(null,'',u)
  })
  window.addEventListener('popstate', () => {
    if (urlLanguage() !== (root.lang === 'en')) setLanguage(urlLanguage())
  })

  // Entry animation is progressive. Content is visible without scripting.
  if (!reduced.matches && 'IntersectionObserver' in window) {
    const enter = new IntersectionObserver(entries => {
      entries.forEach(({target,isIntersecting})=>{
        if (!isIntersecting) return
        target.classList.add('arrive')
        enter.unobserve(target)
      })
    }, {threshold:.05})
    all('.showcase, .install .content, .questions').forEach(el => enter.observe(el))
  }
})()
