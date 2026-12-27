(() => {
  if (!['www.youtube.com', 'youtube.com'].includes(location.hostname) ||
      location.protocol !== 'https:' || location.pathname !== '/watch' ||
      !document.head || document.querySelector('style[data-rift-video]')) return;
  const style = document.createElement('style');
  style.dataset.riftVideo = '1';
  style.textContent = `
    ytd-watch-flexy #cinematics,
    ytd-watch-flexy #cinematics-container,
    ytd-watch-flexy #related,
    ytd-watch-flexy #comments {
      display: none !important;
    }
  `;
  document.head.append(style);
})();
