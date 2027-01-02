(() => {
  'use strict';
  const one = (s, root = document) => root.querySelector(s);
  const all = (s, root = document) => [...root.querySelectorAll(s)];
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  const ease = 'cubic-bezier(.19,.77,.18,1)';

  function breeze(box) {
    for (let i=0; i<18; i++) {
      const leaf = document.createElement('i');
      leaf.style.cssText = '--x:' + ((i*17)%103-11) + '%;--y:' + (49+(i*19)%46) +
        '%;--size:' + (3+i%5) + 'px;--delay:-' + (i*2.37) + 's;--dur:' + (6+i%6) + 's';
      box.append(leaf);
    }
  }
  breeze(one('.breeze'));

  // Keep the full-size links available even if the gallery script never runs.
  const stage = one('.stage');
  const frames = all('figure',stage);
  const strip = one('.strip');
  const [prev,next] = all('.paging button');
  let current = 0, sequence = 0;
  const thumbs = frames.map((frame, i) => {
    const btn = document.createElement('button');
    const img = one('img',frame).cloneNode();
    img.alt = '';
    btn.append(img, frame.dataset.tab);
    btn.setAttribute('aria-label',one('h3',frame).textContent);
    btn.setAttribute('aria-controls',frame.id);
    btn.addEventListener('click',() => select(i, i >= current ? 1 : -1));
    strip.append(btn);
    return btn;
  });
  stage.classList.add('ready');
  one('.gallery-bar').hidden = false;
  const reveal = (node, props, duration) => {
    if (!reduced.matches) node.animate(props, {duration,easing:ease});
  };
  function select(index, dir = 0) {
    const last = current;
    current = (index+frames.length)%frames.length;
    if (dir && current===last) return;
    const id = ++sequence;
    const frame = frames[current];
    const img = one('img',frame);
    img.loading = 'eager';
    frames.forEach((el,i) => {
      el.classList.toggle('current',i===current);
      el.classList.toggle('leaving',!!dir && i===last);
      el.setAttribute('aria-hidden',String(i!==current));
      one('a',el).tabIndex = i===current ? 0 : -1;
      thumbs[i].setAttribute('aria-pressed',String(current===i));
      [el,one('img',el)].forEach(n => n.getAnimations().forEach(a=>a.cancel()));
    });
    const caption=one('.caption');
    caption.replaceChildren(...all('figcaption > *',frame).map(n=>n.cloneNode(true)));
    one('.paging a').href = one('a',frame).href;
    one('.paging span').textContent = (current+1)+' / '+frames.length;
    if (!dir) return;
    const b=thumbs[current].getBoundingClientRect(), track=strip.getBoundingClientRect();
    if(b.left<track.left || b.right>track.right)
      strip.scrollBy({left:b.left-track.left+(b.width-track.width)/2,behavior:reduced.matches?'instant':'smooth'});
    reveal(frame,[{opacity:0},{opacity:1}],500);
    reveal(img,[{transform:'translateX('+dir*7+'%) scale(.93)'},{transform:'none'}],750);
    reveal(caption,[{opacity:0,transform:'translateY(9px)'},{opacity:1,transform:'none'}],450);
    setTimeout(()=>{if(id===sequence) frames[last].classList.remove('leaving')},760);
  }
  select(0);
  prev.onclick=()=>select(current-1,-1);
  next.onclick=()=>select(current+1,1);
  one('.gallery').addEventListener('keydown',e=>{
    if(!['ArrowLeft','ArrowRight'].includes(e.key)) return;
    e.preventDefault();
    const changeFocus = e.target.closest('.strip,.stage a');
    e.key==='ArrowLeft' ? prev.click() : next.click();
    if(changeFocus) thumbs[current].focus({preventScroll:true});
  });
  let start,swiped=false;
  stage.onpointerdown=e=>{start=[e.clientX,e.clientY];swiped=false};
  stage.ondragstart=e=>e.preventDefault();
  stage.onpointercancel=()=>{start=null};
  stage.onpointerup=e=>{
    if (!start) return;
    const dx=e.clientX-start[0],dy=e.clientY-start[1];
    start=null;
    if (Math.abs(dx)>Math.max(36,Math.abs(dy)*1.5)) {
      swiped=true;dx>0?prev.click():next.click();
    }
  };
  stage.onclick=e=>{if(swiped && e.detail) e.preventDefault();swiped=false};
  if('IntersectionObserver' in window) {
    const seen=new IntersectionObserver(entries=>{
      for(const {target,isIntersecting} of entries) if(isIntersecting) {
        seen.unobserve(target);
        if(target===stage) reveal(one('.current img',stage),[{transform:'translateY(7%) scale(.94)'},{transform:'none'}],1000);
        if(target.matches('.chart')) all('meter',target).forEach((bar,i)=>{
          bar.style.transformOrigin='left';
          reveal(bar,[{transform:'scaleX(.05)'},{transform:'scaleX(1)'}],750+150*i);
        });
        if(target.matches('.features')) all(':scope > div',target).forEach((el,i)=>
          reveal(el,[{opacity:.1,transform:'translateY(22px)'},{opacity:1,transform:'none'}],650+160*i));
      }
    },{threshold:.15});
    [stage,one('.features'),one('.chart')].forEach(el=>seen.observe(el));
  }

  const tour = one('#tour');
  const video = one('.tour-video', tour);
  const scrub = one('.transport input', tour);
  const pause = one('.pause', tour);
  const full = one('.expand', tour);
  const progress = one('output', tour);
  const notice = one('.tour-notice', tour);
  const download = one('a', notice);
  let hideTimer, loadingTimer, ownsFullscreen = false;

  function controls() {
    clearTimeout(hideTimer);
    tour.classList.remove('clean');
    if (!video.paused && notice.hidden) {
      hideTimer = setTimeout(() => tour.classList.add('clean'), 1650);
    }
  }

  function message(text = '', failed = false) {
    clearTimeout(loadingTimer);
    one('span', notice).textContent = text;
    download.hidden = !failed;
    notice.hidden = !text;
    if (text) controls();
  }

  function buffering() {
    clearTimeout(loadingTimer);
    loadingTimer = setTimeout(() => {
      if (tour.open && !video.paused && video.readyState < 3) message('Loading tour…');
    }, 400);
  }

  const clock = seconds => '0:' + String(Math.floor(seconds)).padStart(2, '0');
  function time() {
    const end = video.duration || 19;
    scrub.max = end;
    scrub.value = video.currentTime;
    progress.textContent = clock(video.currentTime) + ' / ' + clock(end);
  }

  function state() {
    pause.setAttribute('aria-label', video.paused ? 'Play' : 'Pause');
    pause.innerHTML = video.paused
      ? '<svg viewBox="0 0 20 20" width="18" aria-hidden="true" fill="currentColor"><path d="M4 2L18 10L4 18Z"/></svg>'
      : '<svg viewBox="0 0 20 20" width="18" aria-hidden="true" fill="currentColor"><path d="M4 3H8V17H4ZM12 3H16V17H12Z"/></svg>';
  }

  async function play(clean = false) {
    if (!video.src || video.error) video.src = download.href;
    message();
    buffering();
    try {
      await video.play();
      if (clean && tour.open && !video.paused) {
        clearTimeout(hideTimer);
        tour.classList.add('clean');
      }
    } catch (error) {
      if (!tour.open || error.name === 'AbortError') return;
      if (error.name === 'NotAllowedError') message('Press Play to start the tour.');
      else message('The tour could not play. Try again or save the video.', true);
    }
  }

  function toggle() {
    if (video.paused) play();
    else video.pause();
  }
  function restart() {
    video.currentTime = 0;
    play(true);
  }
  function openTour() {
    if (tour.open) return;
    tour.showModal();
    video.muted = true;
    if (video.readyState) video.currentTime = 0;
    time();
    controls();
    play();
  }

  video.addEventListener('loadedmetadata', time);
  video.addEventListener('timeupdate', time);
  video.addEventListener('waiting', buffering);
  video.addEventListener('playing', () => { message(); state(); controls() });
  video.addEventListener('pause', () => {
    if (!video.error) message();
    state();
    controls();
  });
  video.addEventListener('error', () => {
    if (tour.open) message('The tour could not play. Try again or save the video.', true);
    state();
  });
  video.onclick = e => {
    if (e.pointerType !== 'touch') toggle();
  };
  pause.onclick = toggle;
  one('.replay', tour).onclick = restart;
  scrub.oninput = () => {
    const position = Number(scrub.value);
    video.pause();
    video.currentTime = position;
    time();
  };

  full.hidden = !document.fullscreenEnabled && !video.webkitEnterFullscreen;
  full.onclick = async () => {
    try {
      if (document.fullscreenElement) await document.exitFullscreen();
      else if (document.fullscreenEnabled) {
        await document.documentElement.requestFullscreen();
        ownsFullscreen = true;
      } else if (video.webkitEnterFullscreen) video.webkitEnterFullscreen();
    } catch { controls() }
  };
  document.addEventListener('fullscreenchange', () => {
    if (!document.fullscreenElement) ownsFullscreen = false;
    full.setAttribute('aria-label', document.fullscreenElement ? 'Exit full screen' : 'Full screen');
  });
  one('.exit-tour').onclick = () => tour.close();
  tour.addEventListener('close', () => {
    video.pause();
    clearTimeout(hideTimer);
    clearTimeout(loadingTimer);
    if (ownsFullscreen && document.fullscreenElement) document.exitFullscreen().catch(() => {});
    if (location.hash === '#tour') history.replaceState(null, '', location.pathname + location.search);
  });
  document.addEventListener('visibilitychange', () => {
    if (document.hidden && tour.open) video.pause();
  });
  tour.onpointermove = controls;
  tour.onpointerdown = controls;
  tour.onkeydown = e => {
    controls();
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.key === ' ') { e.preventDefault(); if (!e.repeat) toggle() }
    if (e.key.toLowerCase() === 'r' && !e.repeat) restart();
    if (e.key.toLowerCase() === 'f' && !e.repeat) full.click();
    if (e.key === 'Tab') video.pause();
  };
  all('[data-tour]').forEach(btn => { btn.hidden = false; btn.onclick = openTour });
  function hashTour() {
    if (location.hash === '#tour') openTour();
    else if (tour.open) tour.close();
  }
  window.addEventListener('hashchange', hashTour);
  hashTour();
})();
