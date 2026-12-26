(() => {
  // Share the guide's theme preference without replacing rustdoc's search or settings.
  const media = window.matchMedia('(prefers-color-scheme: dark)')
  let preference
  try {
    preference = localStorage.getItem('starlight-theme')
  } catch {
    // Storage can be unavailable for local files or restricted browser sessions.
  }

  function applyTheme() {
    const explicit = preference === 'light' || preference === 'dark'
    const theme = explicit ? preference : media.matches ? 'dark' : 'light'
    document.documentElement.dataset.theme = theme
    try {
      localStorage.setItem('rustdoc-theme', theme)
      localStorage.setItem('rustdoc-use-system-theme', String(!explicit))
      localStorage.setItem('rustdoc-preferred-dark-theme', 'dark')
      localStorage.setItem('rustdoc-preferred-light-theme', 'light')
    } catch {
      // The current page still works without storing a preference.
    }
  }

  applyTheme()
  media.addEventListener('change', applyTheme)
  document.addEventListener('DOMContentLoaded', () => {
    const root = new URL(document.querySelector('meta[name="rustdoc-vars"]').dataset.rootPath, location.href)
    document.getElementById('contour-logo').src = new URL('contour.svg', root).href
    for (const icon of document.querySelectorAll('link[rel="icon"], link[rel="alternate icon"]')) {
      icon.href = new URL('contour.svg', root).href
      icon.type = 'image/svg+xml'
    }
    document.getElementById('contour-api').href = new URL('contour/', root).href
    if (location.protocol !== 'file:') {
      const guide = new URL('../', root)
      for (const link of document.querySelectorAll('[data-guide]')) {
        link.href = new URL(link.dataset.guide, guide).href
      }
    }
    const select = document.getElementById('contour-theme')
    select.value = preference === 'light' || preference === 'dark' ? preference : 'auto'
    select.addEventListener('change', () => {
      preference = select.value
      try {
        if (preference === 'auto') localStorage.removeItem('starlight-theme')
        else localStorage.setItem('starlight-theme', preference)
      } catch {
        // Apply the selection even if storage is unavailable.
      }
      applyTheme()
    })
  })

})()
