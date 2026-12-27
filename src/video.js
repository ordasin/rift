((o) => {
  if (!['www.youtube.com', 'youtube.com'].includes(location.hostname) ||
      location.protocol !== 'https:' || !document.head) return;
  const style = (name, on, css) => {
    let s = document.querySelector(`style[data-rift-${name}]`);
    if (!on) { s?.remove(); return; }
    if (s) return;
    s = document.createElement('style');
    s.setAttribute(`data-rift-${name}`, '1');
    s.textContent = css;
    document.head.append(s);
  };
  const watch = location.pathname === '/watch';
  style('video', o.eco && watch, `
    ytd-watch-flexy #cinematics,
    ytd-watch-flexy #cinematics-container,
    ytd-watch-flexy #related,
    ytd-watch-flexy #comments { display: none !important; }`);
  style('ultra', o.ultra, `
    #cinematics, #cinematics-container, ytd-video-preview, #video-preview,
    ytd-moving-thumbnail-renderer, .ytp-ce-element { display: none !important; }
    ytd-app *, ytd-app *::before, ytd-app *::after {
      animation: none !important; transition: none !important;
      backdrop-filter: none !important; }`);
  // Best effort: YouTube does not document these player methods.
  const order = [['hd1080', 1080], ['hd720', 720], ['large', 480], ['medium', 360], ['small', 240], ['tiny', 144]];
  const player = () => document.querySelector('#movie_player');
  const busy = (p) => p.classList.contains('ad-showing');
  const old = window.__riftCap ?? 0;
  window.__riftCap = watch ? o.cap : 0;
  const apply = () => {
    const p = player();
    const cap = window.__riftCap;
    if (!cap || !p?.setPlaybackQualityRange || busy(p)) return;
    const levels = p.getAvailableQualityLevels?.() ?? [];
    const level = order.find(([n, h]) => h <= cap && levels.includes(n));
    // A range with a lower bound is ignored by some sessions; an exact level is respected.
    if (level && p.getPlaybackQuality() !== level[0]) p.setPlaybackQualityRange(level[0], level[0]);
  };
  if (!window.__riftWatch && o.cap) {
    window.__riftWatch = true;
    // Ads and new videos reset the level. The size change reports it without polling.
    for (const e of ['resize', 'playing']) document.addEventListener(e, (ev) => {
      if (ev.target?.matches?.('#movie_player video')) window.__riftApply?.();
    }, true);
  }
  window.__riftApply = apply;
  if (window.__riftCap) apply();
  else if (old && watch) player()?.setPlaybackQualityRange?.('auto', 'auto');
})
