(() => {
  if (!['www.youtube.com','youtube.com'].includes(location.hostname) ||
      location.pathname !== '/watch' || !document.head ||
      document.querySelector('style[data-rift-mini]')) return;
  const s = document.createElement('style');
  s.dataset.riftMini = '1';
  s.textContent = `
    html:has(#movie_player),body:has(#movie_player){overflow:hidden!important;background:#000!important}
    /* Keep non-player columns out of the layout during interactive resizing. */
    ytd-watch-flexy:has(#movie_player) #secondary,
    ytd-watch-flexy:has(#movie_player) #below,
    body:has(#movie_player) ytd-masthead {display:none!important}
    #movie_player, #movie_player .html5-video-container,
    #movie_player video.html5-main-video, #movie_player .ytp-chrome-bottom {
      transition: none !important;
      animation: none !important;
    }
    #movie_player {position:fixed!important; inset:0!important; width:100vw!important;
      height:100vh!important; z-index:2147483640!important; background:#000!important}
    #movie_player .html5-video-container {width:100vw!important;height:100vh!important}
    #movie_player video.html5-main-video {position:fixed!important;width:100vw!important;height:100vh!important;
      object-fit:contain!important;top:0!important;left:0!important}
    #movie_player .ytp-chrome-bottom {left:2%!important;width:96%!important}
  `;
  document.head.append(s);
  window.dispatchEvent(new Event('resize'));
})();
