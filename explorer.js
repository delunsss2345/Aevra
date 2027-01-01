(() => {
  const $ = (id) => document.getElementById(id);
  const icon = (name) => `<svg aria-hidden="true" class="ico"><use href="#i-${name}"/></svg>`;
  const { places, album, folders, notes, library } = sampleWorkspace;
  const compact = matchMedia('(max-width:800px)');
  const sidebar = document.querySelector('aside');
  const dialog = $('viewer');
  const search = $('search');
  const demo = $('demo');
  let path = ['Home'],
    cursor = 0,
    selected = '',
    split = false,
    list = false,
    dragging = '';
  let collection = [],
    visible = [],
    slides = [],
    slide = 0;
  const current = () => path[cursor];
  const isFolder = (name) => Object.hasOwn(library, name);
  const print = (name) =>
    `<i class="print" style="--pos:${['left top', 'right top', 'left bottom', 'right bottom'][album.indexOf(name)]}"></i>`;
  function thumbnail(name) {
    if (album.includes(name)) return print(name);
    if (!isFolder(name)) return '<i class="paper"></i>';
    const [symbol, hue] = folders[name] || [places[name], 204];
    return `<i class="folder" style="--h:${hue}">${icon(symbol)}</i>`;
  }
  for (const [name, symbol] of Object.entries(places)) {
    const button = document.createElement('button');
    button.dataset.path = name;
    button.innerHTML = icon(symbol) + name;
    $('places').append(button);
  }
  const move = document.createElement('button');
  move.id = 'move';
  move.textContent = 'Move →';
  $('reset').before(move);
  function showSide(open) {
    sidebar.hidden = !open;
    $('sidebar').setAttribute('aria-expanded', String(open));
  }
  function mark() {
    demo
      .querySelectorAll('.file')
      .forEach((el) => el.setAttribute('aria-pressed', String(el.dataset.name === selected)));
    const count = visible.length;
    $('selection-status').textContent = selected
      ? selected + ' selected'
      : count + ' item' + (count === 1 ? '' : 's');
    move.hidden = !split || !selected || isFolder(selected);
    move.textContent = collection.includes(selected) ? '← Move' : 'Move →';
  }
  function paint(node, names, hint) {
    node.replaceChildren();
    if (!names.length) node.innerHTML = '<div class="empty">' + hint + '</div>';
    for (const name of names) {
      const button = document.createElement('button');
      button.className = 'file';
      button.dataset.name = name;
      button.draggable = split && !isFolder(name);
      button.title = isFolder(name)
        ? 'Open ' + name
        : 'Select, then press Space or click again for Quick Look';
      button.innerHTML = `<div class="thumbnail">${thumbnail(name)}</div><span>${name}</span>`;
      node.append(button);
    }
  }
  function render() {
    const term = search.value.trim().toLowerCase();
    const items = term ? [...new Set(Object.values(library).flat())] : library[current()];
    visible = items.filter((n) => n.toLowerCase().includes(term) && !collection.includes(n));
    $('location').textContent = term ? 'Search results' : current();
    $('back').disabled = cursor === 0 && !search.value;
    $('forward').disabled = cursor === path.length - 1;
    sidebar
      .querySelectorAll('button')
      .forEach((el) => el.setAttribute('aria-current', String(el.dataset.path === current() && !term)));
    demo.classList.toggle('list', list);
    for (const [id, active] of Object.entries({ split, grid: !list, list })) {
      $(id).setAttribute('aria-pressed', String(active));
    }
    $('other').hidden = !split;
    paint($('files'), visible, term ? 'No matching files' : 'No files here');
    paint($('collection'), collection, 'Drag a file here or select it and tap Move.');
    mark();
  }
  function refresh() {
    search.value = '';
    selected = '';
    if (compact.matches) showSide(false);
    render();
    $('files').parentNode.scrollTop = 0;
  }
  function openFolder(name) {
    if (current() !== name) {
      path.splice(cursor + 1, Infinity, name);
      cursor++;
    }
    refresh();
  }
  function showSlide(direction = 0) {
    slide = (slide + direction + slides.length) % slides.length;
    const name = slides[slide];
    $('filename').textContent = name;
    $('preview').replaceChildren();
    if (album.includes(name)) $('preview').innerHTML = print(name);
    else {
      const p = document.createElement('p');
      p.textContent = notes[name];
      $('preview').append(p);
    }
    $('prev').disabled = $('next').disabled = slides.length < 2;
    if (!dialog.open) dialog.showModal();
  }
  function look(name) {
    slides = (collection.includes(name) ? collection : visible).filter((n) => !isFolder(n));
    if (!slides.length) slides = album;
    slide = Math.max(0, slides.indexOf(name));
    showSlide();
  }
  function toggleSplit(active) {
    split = active;
    if (!split) collection = [];
    selected = '';
    render();
  }
  function transfer(name, toRight) {
    if (!split || !name || isFolder(name) || toRight === collection.includes(name)) return;
    if (toRight && visible.includes(name)) collection.push(name);
    else if (!toRight) collection = collection.filter((n) => n !== name);
    selected = '';
    render();
    $('selection-status').textContent = name + (toRight ? ' moved to Collection' : ' restored');
  }
  move.onclick = () => transfer(selected, !collection.includes(selected));
  for (const pane of demo.querySelectorAll('.pane')) {
    const right = pane.id === 'other';
    pane.ondragstart = (e) => {
      dragging = e.target.closest('.file')?.dataset.name || '';
      e.dataTransfer.setData('text/plain', dragging);
      e.dataTransfer.effectAllowed = 'move';
    };
    pane.ondragover = (e) => {
      if (!dragging || right === collection.includes(dragging)) return;
      e.preventDefault();
      pane.classList.add('over');
    };
    pane.ondragleave = (e) => {
      if (!pane.contains(e.relatedTarget)) pane.classList.remove('over');
    };
    pane.ondrop = (e) => {
      e.preventDefault();
      pane.classList.remove('over');
      transfer(dragging, right);
      dragging = '';
    };
  }
  demo.ondragend = () => {
    dragging = '';
    demo.querySelectorAll('.over').forEach((el) => el.classList.remove('over'));
  };
  demo.onclick = (e) => {
    const target = e.target.closest('button');
    if (!target) return;
    if (target.dataset.path) openFolder(target.dataset.path);
    const name = target.dataset.name;
    if (!name) return;
    if (isFolder(name)) openFolder(name);
    else if (selected === name) look(name);
    else {
      selected = name;
      mark();
    }
  };
  demo.onkeydown = (e) => {
    if (e.target === search) return;
    const name = e.target.closest('.file')?.dataset.name;
    if (name && !isFolder(name) && e.key === ' ') {
      e.preventDefault();
      if (!e.repeat) look(name);
    }
    if (e.key === 'Escape') {
      selected = '';
      mark();
      if (compact.matches) showSide(false);
    }
  };
  dialog.onkeydown = (e) => {
    if (e.key === 'ArrowLeft') showSlide(-1);
    if (e.key === 'ArrowRight') showSlide(1);
    if (e.key === ' ' && !e.repeat) {
      e.preventDefault();
      dialog.close();
    }
  };
  $('close').onclick = () => dialog.close();
  $('prev').onclick = () => showSlide(-1);
  $('next').onclick = () => showSlide(1);
  $('sidebar').onclick = () => showSide(sidebar.hidden);
  compact.addEventListener('change', () => showSide(!compact.matches));
  $('back').onclick = () => {
    if (!search.value && cursor) cursor--;
    refresh();
  };
  $('forward').onclick = () => {
    if (cursor < path.length - 1) cursor++;
    refresh();
  };
  $('grid').onclick = () => {
    list = false;
    render();
  };
  $('list').onclick = () => {
    list = true;
    render();
  };
  $('split').onclick = () => toggleSplit(!split);
  $('close-pane').onclick = () => toggleSplit(false);
  $('reset').onclick = () => {
    path = ['Home'];
    cursor = 0;
    list = split = false;
    collection = [];
    showSide(!compact.matches);
    refresh();
  };
  search.oninput = () => {
    selected = '';
    if (compact.matches) showSide(false);
    render();
  };
  search.onkeydown = (e) => {
    if (e.key === 'Escape') {
      search.value = '';
      search.oninput();
    }
    if (e.key === 'Enter') $('files').querySelector('button')?.focus();
  };
  $('try-search').onclick = () => {
    search.focus({ preventScroll: true });
    search.select();
  };
  $('try-look').onclick = () => look(selected);
  $('try-split').onclick = () => toggleSplit(!split);
  document.querySelectorAll('[data-action]').forEach(
    (el) =>
      (el.onclick = () => {
        const action = el.dataset.action;
        if (action !== 'look') demo.scrollIntoView({ block: 'center' });
        if (action === 'search') {
          search.value = 'lake';
          search.oninput();
          $('try-search').click();
        }
        if (action === 'look') {
          slides = album;
          slide = 0;
          showSlide();
        }
        if (action === 'split') {
          openFolder('Pictures');
          list = false;
          toggleSplit(true);
        }
      }),
  );
  showSide(!compact.matches);
  render();
})();
