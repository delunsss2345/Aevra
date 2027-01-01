(() => {
  const button = document.getElementById('copy-hash');
  const hash = document.getElementById('checksum');
  const status = document.getElementById('copy-status');
  button.addEventListener('click', async () => {
    const value = hash.textContent.trim();
    try {
      await navigator.clipboard.writeText(value);
      status.textContent = 'Checksum copied.';
      button.textContent = 'Copied';
      setTimeout(() => {
        button.textContent = 'Copy SHA-256';
      }, 1800);
    } catch {
      const range = document.createRange();
      range.selectNodeContents(hash);
      const selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      status.textContent = 'Checksum selected. Copy it using your keyboard or menu.';
    }
  });
})();
