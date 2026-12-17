/* Rutebook — code shared by the main window and the desktop widgets */
(function () {
  const { invoke } = window.__TAURI__.core;

  /* ───────────────── widget themes ─────────────────
     bg     CSS background of the widget (classic uses the note's own color instead)
     fg/mut text + muted text, bar/barh header + hover, line border, acc accent (bullets, checkboxes, player)
     dark   true when the background is dark (decides scrollbar / player tints)                       */
  const THEMES = [
    { id: 'classic', name: 'Classic', note: 'Sticky-note colors', bg: null, preview: '#fff3a3', fg: '#22242b', dark: false },
    { id: 'midnight', name: 'Midnight', bg: 'linear-gradient(160deg,#141e30 0%,#243b55 100%)',
      fg: '#e8eefc', mut: 'rgba(232,238,252,.6)', bar: 'rgba(255,255,255,.07)', barh: 'rgba(255,255,255,.15)',
      line: 'rgba(140,170,255,.3)', acc: '#7aa2ff', dark: true },
    { id: 'aurora', name: 'Aurora', bg: 'linear-gradient(145deg,#0b1d3a 0%,#14485a 50%,#5b2f8f 100%)',
      fg: '#eafff8', mut: 'rgba(234,255,248,.62)', bar: 'rgba(255,255,255,.08)', barh: 'rgba(255,255,255,.16)',
      line: 'rgba(106,247,207,.32)', acc: '#6af7cf', dark: true },
    { id: 'sunset', name: 'Sunset', bg: 'linear-gradient(150deg,#ff9966 0%,#ff5e62 55%,#b83a7e 100%)',
      fg: '#ffffff', mut: 'rgba(255,255,255,.75)', bar: 'rgba(0,0,0,.14)', barh: 'rgba(0,0,0,.24)',
      line: 'rgba(255,255,255,.38)', acc: '#fff1c9', dark: true, shadow: '0 1px 2px rgba(80,0,40,.35)' },
    { id: 'ocean', name: 'Ocean', bg: 'linear-gradient(155deg,#00c6fb 0%,#0575e6 60%,#021b79 100%)',
      fg: '#ffffff', mut: 'rgba(255,255,255,.75)', bar: 'rgba(0,0,0,.14)', barh: 'rgba(0,0,0,.25)',
      line: 'rgba(255,255,255,.34)', acc: '#c4f4ff', dark: true, shadow: '0 1px 2px rgba(0,20,80,.35)' },
    { id: 'forest', name: 'Forest', bg: 'linear-gradient(155deg,#71b280 0%,#2f7a5f 50%,#134e5e 100%)',
      fg: '#f2fff6', mut: 'rgba(242,255,246,.72)', bar: 'rgba(0,0,0,.14)', barh: 'rgba(0,0,0,.25)',
      line: 'rgba(212,255,184,.34)', acc: '#d4ffb8', dark: true, shadow: '0 1px 2px rgba(0,40,30,.35)' },
    { id: 'sakura', name: 'Sakura', bg: 'linear-gradient(155deg,#fff0f5 0%,#ffd1e1 55%,#f9a8c6 100%)',
      fg: '#4a2236', mut: 'rgba(74,34,54,.6)', bar: 'rgba(224,80,122,.12)', barh: 'rgba(224,80,122,.24)',
      line: 'rgba(224,80,122,.32)', acc: '#e0507a', dark: false },
    { id: 'mocha', name: 'Mocha', bg: 'linear-gradient(160deg,#4a342a 0%,#2b1d16 100%)',
      fg: '#f5e6d3', mut: 'rgba(245,230,211,.62)', bar: 'rgba(255,255,255,.07)', barh: 'rgba(255,255,255,.15)',
      line: 'rgba(224,169,109,.3)', acc: '#e0a96d', dark: true },
    { id: 'neon', name: 'Neon Night', bg: 'linear-gradient(160deg,#0a0a16 0%,#150a24 100%)',
      fg: '#e9fbff', mut: 'rgba(233,251,255,.6)', bar: 'linear-gradient(90deg,rgba(0,240,255,.2),rgba(255,43,214,.2))', barh: 'rgba(255,255,255,.16)',
      line: 'rgba(0,240,255,.55)', acc: '#00f0ff', dark: true, marker: '◆',
      glow: 'inset 0 0 22px rgba(255,43,214,.28), inset 0 0 0 1px rgba(255,43,214,.35)' },
    { id: 'terminal', name: 'Terminal', bg: '#050a06',
      fg: '#7dff8a', mut: 'rgba(125,255,138,.55)', bar: 'rgba(57,255,20,.1)', barh: 'rgba(57,255,20,.2)',
      line: 'rgba(57,255,20,.4)', acc: '#39ff14', dark: true, marker: '>',
      font: '"Cascadia Mono",Consolas,"Courier New",monospace', glow: 'inset 0 0 30px rgba(57,255,20,.1)' },
    { id: 'paper', name: 'Paper', bg: 'linear-gradient(90deg,transparent 34px,rgba(214,76,76,.5) 34px,rgba(214,76,76,.5) 35px,transparent 35px),linear-gradient(180deg,#fdf8ea,#f6edd5)',
      fg: '#3a3226', mut: 'rgba(58,50,38,.55)', bar: 'rgba(120,90,40,.1)', barh: 'rgba(120,90,40,.2)',
      line: 'rgba(120,90,40,.28)', acc: '#b5532f', dark: false,
      font: 'Georgia,"Times New Roman",serif', pad: '8px 13px 12px 48px' },
    { id: 'glass', name: 'Smoked Glass', bg: 'linear-gradient(145deg,rgba(255,255,255,.22),rgba(255,255,255,.04) 60%),rgba(18,20,30,.82)',
      fg: '#ffffff', mut: 'rgba(255,255,255,.65)', bar: 'rgba(255,255,255,.09)', barh: 'rgba(255,255,255,.18)',
      line: 'rgba(255,255,255,.38)', acc: '#9fd0ff', dark: true, shadow: '0 1px 2px rgba(0,0,0,.4)' },
  ];
  const themeById = id => THEMES.find(t => t.id === id) || THEMES[0];

  const rgb = hex => {
    let h = hex.replace('#', '');
    if (h.length === 3) h = h.split('').map(c => c + c).join('');
    const v = parseInt(h, 16);
    return [(v >> 16) & 255, (v >> 8) & 255, v & 255];
  };
  const lum = hex => { const [r, g, b] = rgb(hex); return (0.299 * r + 0.587 * g + 0.114 * b) / 255; };

  /** Paints one widget: `root` is the .w element, `note` supplies color + opacity. */
  function applyWidgetTheme(root, theme, note) {
    let t = theme, bg;
    if (theme.id === 'classic') {
      const dark = lum(note.color) < 0.5;
      const fg = dark ? '#f2f3f7' : '#22242b';
      t = { ...theme, dark, fg, mut: dark ? 'rgba(242,243,247,.6)' : 'rgba(34,36,43,.55)', acc: fg,
        bar: dark ? 'rgba(255,255,255,.09)' : 'rgba(0,0,0,.08)', barh: dark ? 'rgba(255,255,255,.14)' : 'rgba(0,0,0,.1)',
        line: dark ? 'rgba(255,255,255,.16)' : 'rgba(0,0,0,.14)' };
      bg = note.color;
    } else bg = theme.bg;
    const set = (k, v) => root.style.setProperty(k, v);
    set('--bgv', bg);
    set('--op', String(note.opacity ?? 0.94));
    set('--fg', t.fg); set('--mut', t.mut); set('--bar', t.bar); set('--barh', t.barh);
    set('--line', t.line); set('--acc', t.acc);
    set('--accfg', t.dark ? '#10131a' : '#ffffff');
    set('--font', t.font || '"Segoe UI",system-ui,sans-serif');
    set('--glow', t.glow || 'none');
    set('--pad', t.pad || '8px 13px 12px');
    set('--tshadow', t.shadow || 'none');
    set('--marker', JSON.stringify(t.marker || '•'));
    set('--vp-acc', 'var(--acc)'); set('--vp-accfg', 'var(--accfg)');
    set('--vp-bg', t.dark ? 'rgba(255,255,255,.1)' : 'rgba(0,0,0,.07)');
    set('--vp-track', t.dark ? 'rgba(255,255,255,.24)' : 'rgba(0,0,0,.18)');
    root.dataset.dark = t.dark ? '1' : '0';
    root.dataset.theme = theme.id;
  }

  /* ───────────────── media (images + voice) ─────────────────
     Files are read once as raw bytes, turned into a blob: URL and cached, so
     re-rendering a note never decodes or re-downloads the same picture twice. */
  const MIME = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp',
    webm: 'audio/webm', ogg: 'audio/ogg', mp3: 'audio/mpeg', m4a: 'audio/mp4', wav: 'audio/wav', aac: 'audio/aac', flac: 'audio/flac' };
  const loading = new Map(), ready = new Map();
  const key = (kind, name) => kind + '/' + name;

  function mediaUrl(kind, name) {
    const k = key(kind, name);
    if (!loading.has(k)) {
      const p = invoke('load_media', { kind, name }).then(buf => {
        const data = buf instanceof ArrayBuffer ? buf : new Uint8Array(buf);
        const ext = name.split('.').pop().toLowerCase();
        const url = URL.createObjectURL(new Blob([data], { type: MIME[ext] || 'application/octet-stream' }));
        ready.set(k, url);
        return url;
      });
      p.catch(() => loading.delete(k)); // a failed load must not be remembered forever
      loading.set(k, p);
    }
    return loading.get(k);
  }
  const mediaUrlSync = (kind, name) => ready.get(key(kind, name)) || null;
  function primeMedia(kind, name, blob) {
    const k = key(kind, name), url = URL.createObjectURL(blob);
    ready.set(k, url); loading.set(k, Promise.resolve(url));
  }
  function forgetMedia(kind, name) {
    const k = key(kind, name), u = ready.get(k);
    if (u) URL.revokeObjectURL(u);
    ready.delete(k); loading.delete(k);
    if (kind === 'audio') { const a = pool.get(name); if (a) { a.pause(); a.removeAttribute('src'); pool.delete(name); } }
  }

  /** <img> that shows instantly when the picture is already cached. */
  function mediaImg(name, cls) {
    const im = document.createElement('img');
    im.className = cls || ''; im.alt = ''; im.draggable = false;
    const u = mediaUrlSync('image', name);
    if (u) im.src = u;
    else mediaUrl('image', name).then(s => { im.src = s; }).catch(() => { im.classList.add('missing'); im.alt = 'Missing image'; });
    return im;
  }

  /* ───────────────── voice player ───────────────── */
  const pool = new Map();           // file name -> shared <audio>, so a re-render never cuts playback
  let playing = null;
  const PLAY = '<svg width="13" height="13" viewBox="0 0 24 24" fill="currentColor"><polygon points="7 4 20 12 7 20"/></svg>';
  const PAUSE = '<svg width="13" height="13" viewBox="0 0 24 24" fill="currentColor"><rect x="6" y="4" width="4.5" height="16" rx="1"/><rect x="13.5" y="4" width="4.5" height="16" rx="1"/></svg>';
  const fmt = s => { s = Math.max(0, Math.round(s || 0)); return Math.floor(s / 60) + ':' + String(s % 60).padStart(2, '0'); };

  function getAudio(name) {
    let a = pool.get(name);
    if (a) return a;
    a = new Audio(); a.preload = 'metadata'; pool.set(name, a);
    // MediaRecorder files report an infinite duration until the browser has scanned them once.
    a.addEventListener('loadedmetadata', () => {
      if (a.duration === Infinity) {
        const fix = () => { a.removeEventListener('timeupdate', fix); a.currentTime = 0; };
        a.addEventListener('timeupdate', fix);
        a.currentTime = 1e101;
      }
    }, { once: true });
    mediaUrl('audio', name).then(u => { a.src = u; }).catch(() => a.dispatchEvent(new Event('error')));
    return a;
  }

  function voicePlayer(name, dur) {
    const a = getAudio(name);
    const btn = document.createElement('button'); btn.className = 'vp-btn'; btn.type = 'button';
    const fill = document.createElement('div'); fill.className = 'vp-fill';
    const track = document.createElement('div'); track.className = 'vp-track'; track.append(fill);
    const time = document.createElement('span'); time.className = 'vp-time';
    const root = document.createElement('div'); root.className = 'vp'; root.append(btn, track, time);
    root.addEventListener('click', e => e.stopPropagation());

    const total = () => (isFinite(a.duration) && a.duration > 0 ? a.duration : (dur || 0));
    const events = ['timeupdate', 'play', 'pause', 'ended', 'loadedmetadata', 'durationchange', 'error'];
    let seen = false;
    const paint = () => {
      if (root.isConnected) seen = true;
      else if (seen) { events.forEach(ev => a.removeEventListener(ev, paint)); return; } // this copy was re-rendered away
      const T = total(), t = a.currentTime || 0;
      fill.style.width = T ? Math.min(100, (t / T) * 100) + '%' : '0%';
      btn.innerHTML = a.paused ? PLAY : PAUSE;
      time.textContent = a.error ? 'unavailable' : (a.paused && t === 0 ? fmt(T) : fmt(t) + ' / ' + fmt(T));
    };
    events.forEach(ev => a.addEventListener(ev, paint));
    btn.onclick = () => {
      if (a.paused) {
        if (playing && playing !== a) playing.pause();
        playing = a;
        a.play().catch(() => paint());
      } else a.pause();
    };
    track.onclick = e => {
      const T = total(); if (!T) return;
      const r = track.getBoundingClientRect();
      a.currentTime = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) * T;
      paint();
    };
    paint();
    return root;
  }

  const style = document.createElement('style');
  style.textContent = `
.vp{display:flex;align-items:center;gap:10px;padding:5px 12px 5px 5px;border-radius:999px;background:var(--vp-bg,rgba(128,128,128,.16));max-width:360px;min-width:0;width:100%}
.vp-btn{width:28px;height:28px;border-radius:50%;border:0;background:var(--vp-acc,#f5b83d);color:var(--vp-accfg,#222);display:grid;place-items:center;cursor:pointer;flex:none;padding:0}
.vp-btn:hover{filter:brightness(1.1)}
.vp-track{flex:1;height:5px;border-radius:3px;background:var(--vp-track,rgba(128,128,128,.3));cursor:pointer;position:relative;min-width:36px}
.vp-track::before{content:"";position:absolute;inset:-9px 0}
.vp-fill{position:absolute;left:0;top:0;bottom:0;border-radius:3px;background:var(--vp-acc,#f5b83d);width:0}
.vp-time{font-size:11.5px;font-variant-numeric:tabular-nums;opacity:.8;white-space:nowrap}
img.blk-img:not([src]),img.blk-img.missing{min-height:70px;background:rgba(128,128,128,.18);border-radius:8px}`;
  document.head.append(style);

  window.RB = { THEMES, themeById, applyWidgetTheme, mediaUrl, mediaUrlSync, primeMedia, forgetMedia, mediaImg, voicePlayer, fmt, MIME };
})();
