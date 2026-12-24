(function () {
  var storageKey = 'ai-pulse-theme';
  var toggleBtn = document.getElementById('theme-toggle');
  var menuBtn = document.getElementById('menu-toggle');
  var nav = document.getElementById('site-nav');

  function currentTheme() {
    return document.documentElement.getAttribute('data-theme') === 'dark' ? 'dark' : 'light';
  }

  function applyTheme(theme) {
    document.documentElement.setAttribute('data-theme', theme);
    if (toggleBtn) {
      var label = toggleBtn.querySelector('.theme-label');
      var next = theme === 'dark' ? 'Light' : 'Dark';
      if (label) {
        label.textContent = next;
      }
      toggleBtn.setAttribute('aria-label', 'Switch to ' + next.toLowerCase() + ' theme');
    }
    window.dispatchEvent(new CustomEvent('ai-pulse-theme-change', { detail: { theme: theme } }));
  }

  applyTheme(currentTheme());

  if (toggleBtn) {
    toggleBtn.addEventListener('click', function () {
      var next = currentTheme() === 'dark' ? 'light' : 'dark';
      try {
        localStorage.setItem(storageKey, next);
      } catch (_) {}
      applyTheme(next);
    });
  }

  if (menuBtn && nav) {
    menuBtn.addEventListener('click', function () {
      var isOpen = nav.classList.toggle('open');
      menuBtn.setAttribute('aria-expanded', String(isOpen));
    });
  }
})();
