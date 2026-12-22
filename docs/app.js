const toggle = document.getElementById('theme-toggle');
const root = document.documentElement;

function setTheme(mode) {
  root.setAttribute('data-theme', mode);
  if (toggle) {
    toggle.textContent = mode === 'dark' ? 'Light Mode' : 'Dark Mode';
  }
}

if (toggle) {
  toggle.addEventListener('click', () => {
    const current = root.getAttribute('data-theme') === 'dark' ? 'light' : 'dark';
    setTheme(current);
  });
}

setTheme('light');
