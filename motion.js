(() => {
  'use strict';
  const one = (s, root = document) => root.querySelector(s);
  const all = (s, root = document) => [...root.querySelectorAll(s)];
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  const ease = 'cubic-bezier(.19,.77,.18,1)';
  const icon = id => '<svg class="ico" aria-hidden="true"><use href="#i-' + id + '"/></svg>';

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


  // The tour mirrors the sample workspace without touching its navigation or selection.
  const tour=one('#tour'),film=one('.film'), scrub=one('.transport input');
  const pause=one('.pause'), full=one('.expand');
  const duration=22000, tracks=[];
  const {album,folders,places}=sampleWorkspace;
  const photo=i=>'<i class="print" style="--pos:'+['left top','right top','left bottom','right bottom'][i]+'"></i>';
  const build = () => {
    const names=[...Object.keys(folders),...album,'Notes.txt'];
    const file=n=>{
      if(album.includes(n)) return photo(album.indexOf(n));
      if(!folders[n]) return '<i class="paper"></i>';
      return '<i class="folder" style="--h:'+folders[n][1]+'">'+icon(folders[n][0])+'</i>';
    };
    const titles=['Find a photo.','Take a closer look.','Move it across.'];
    film.innerHTML=`
      <div class="landscape"></div><div class="evening"></div><div class="breeze"></div>
      <div class="cinema">
        <img src="assets/aevra-mark.svg" class="tour-brand" alt=""/>
        <div class="wordmark">Aevra<span>A lighter file manager for Windows.</span></div>
        ${titles.map((s,i)=>'<div class="film-heading '+(i===1?'light':'')+'">'+s+'</div>').join('')}
        <div class="film-window">
          <div class="film-top">${icon('panel-left')}${icon('chevron-left')}${icon('chevron-right')}
            <span>Home</span><div class="film-query">${icon('search')}<b></b></div>
            ${icon('grid-2x2')}${icon('columns-2')}
          </div>
          <div class="film-body">
            <div class="film-side">${Object.entries(places).map(([n,id])=>'<div>'+icon(id)+n+'</div>').join('')}</div>
            <div class="film-drawer"><div class="film-label">${icon('folder')}Collection</div></div>
            ${names.map(n=>'<div class="film-item"><div class="thumbnail">'+file(n)+'</div>'+n+'</div>').join('')}
          </div>
        </div>
        ${[0,1,3].map(i=>'<div class="shot">'+photo(i)+'</div>').join('')}
        ${[3,2,1,0].map(i=>photo(i).replace('class="print"','class="tour-photo print"')).join('')}
        <svg class="cursor" viewBox="0 0 32 40"><path d="M3 3L27 24L16 25L9 35Z" fill="#122438" stroke="white" stroke-width="2.2" stroke-linejoin="round"/></svg>
      </div>`;
    breeze(one('.breeze',film));
    const birds=one('.intro .swifts').cloneNode(true);
    one('defs',birds).remove();
    one('.cinema').append(birds);
    // Seconds on a common timeline. Every transform resolves from a stable layout box.
    function track(el,keys) {
      const frames=keys.map(([s,opacity,transform='none',easing=ease])=>({
        offset:s/22,opacity,transform:reduced.matches?'none':transform,easing
      }));
      if(frames[0].offset>0) frames.unshift({...frames[0],offset:0});
      if(frames.at(-1).offset<1) frames.push({...frames.at(-1),offset:1});
      const anim=el.animate(frames,{duration,fill:'both'});
      anim.pause();
      tracks.push(anim);
    }
    const pos=(x,y,z=1,a=0)=>'translate('+x+'px,'+y+'px) scale('+z+') rotate('+a+'deg)';
    track(one('.landscape'),[[0,1,'scale(1.02)','linear'],[11,1,'scale(1.095)','linear'],[22,1,'scale(1.02)']]);
    track(one('.evening'),[[0,0],[6.4,0],[7.6,1],[12.1,1],[13.5,0],[22,0]]);
    track(birds,[[0,1],[2.5,1,pos(125,-50,.87)],[3.5,0,pos(220,-95,.6)],[18,0,pos(-160,38,.9)],[21.99,1]]);
    for(const [i,el] of [one('.tour-brand'),one('.wordmark')].entries()) {
      track(el,[[0,1],[1.95,1],[2.65,0,pos(0,-75,.91)],[18.76+i*.14,0,pos(0,45,.92)],[20+i*.17,1]]);
    }
    all('.film-heading').forEach((el,i)=>{
      const [a,b]=[[2.4,6.25],[6.85,11.95],[12.75,17.3]][i];
      track(el,[[a,0,pos(0,26)],[a+.68,1],[b,1],[b+.42,0,pos(0,-20)]]);
    });
    track(one('.film-window'),[
      [2.12,0,pos(0,144,.78)],[3.15,1],[5.55,1],[6.4,1,pos(125,25,1.17)],
      [7.12,0,pos(0,32,.74)],[12.2,0,pos(0,48,.84)],[13.12,1],[17.3,1],[18.15,0,pos(0,80,.74)]]);
    track(one('.film-drawer'),[[12.45,0,pos(375,0)],[13.56,1]]);
    const nodes=all('.film-item');
    nodes[5].classList.add('moving-photo');
    nodes.forEach((el,i)=>{
      const x=191+i%5*148, y=27+Math.floor(i/5)*158;
      el.style.left=x+'px';el.style.top=y+'px';
      const d=(i%5)*.048+Math.floor(i/5)*.1;
      const keys=[[2.48+d,0,pos(0,35,.75)],[3.24+d,1]];
      if(i!==5)keys.push([4.42,1],[4.83,0,pos(0,15,.87)]);
      if(i>=5&&i<=8){
        const j=i-5;
        if(i===5)keys.push([4.51,1],[5.23,1,pos(0,-158)],[7.04,1,pos(0,-158)],[7.3,0]);
        const origin=(dx=0,dy=0,k=1,r=0)=>pos(220+j%2*166-x+dx,34+Math.floor(j/2)*145-y+dy,k,r);
        keys.push([12.54+d,0,origin(0,36,.77)],[13.5+d,1,origin()]);
        if(i===5)keys.push([14.66,1,origin()],[15.05,1,origin(4,-9,1.09,-3)],
          [15.59,1,origin(205,-39,1.09,3),'cubic-bezier(.5,0,.15,1)'],[16.24,1,origin(389,26)] );
      }
      track(el,keys);
    });
    const shots=all('.shot');
    shots.forEach((el,i)=>{
      const a=[6.42,8.58,10.26][i],b=[8.58,10.26,12.05][i];
      track(el,[[a,0,i?pos(278,10,.83,7):pos(-230,-44,.17,-5)],[a+.67,1],
        [b,1,pos(0,0,1.025)],[b+.68,0,i===2?pos(0,30,.67,4):pos(-300,30,.84,-9)]]);
    });
    all('.tour-photo').forEach((el,i)=>{
      const x=(i-1.5)*202;
      track(el,[[17.33+i*.06,0,pos(x,145,.55)],[18.21+i*.045,1,pos(x,Math.abs(x)*.17-20,1.12,x*.039)],
        [18.6,1,pos(x,Math.abs(x)*.17-20,1.12,x*.039)],[19.28,0,pos(0,-146,.17)]]);
    });
    track(one('.cursor'),[[3.12,0,pos(449,490)],[3.99,1,pos(672,204)],[4.19,1,pos(672,204,.77)],
      [4.45,1,pos(672,204)],[5.54,1,pos(312,326)],[5.72,1,pos(312,326,.77)],[6.15,0,pos(312,326)],
      [13.2,0,pos(810,221)],[14.49,1,pos(341,328)],[14.8,1,pos(341,328,.78)],
      [15.05,1,pos(345,319)],[15.59,1,pos(546,289),'cubic-bezier(.5,0,.15,1)'],
      [16.24,1,pos(730,354)],[16.92,0,pos(790,389)]]);
    // In reduced motion mode use static compositions, including the two panes.
    if(reduced.matches) {
      one('.cursor').hidden=true;
      all('.tour-photo').forEach((n,i)=>n.hidden=i!==3);
      nodes.forEach((el,i)=>{
        if(i<5||i>8) return;
        el.dataset.compact=String(i-5);
      });
    }
  };
  const progress=one('output',tour);
  let raf=0,hideTimer,playing=false,ms=0,ownsFullscreen=false,lastLabel='';
  function draw(time) {
    ms=Math.min(time,duration);
    const s=ms/1000;
    scrub.value=s;
    const label=[Math.floor(s),s>=12.3,s>5.59&&s<7,s>14.7&&s<16.34,
      s>4.18&&s<6.8?'lake'.slice(0,Math.floor((s-4.18)*5.4)+1):''];
    if(lastLabel!==label.join()) {
      lastLabel=label.join();
      const [sec,pics,found,held,term]=label;
      progress.textContent='0:'+String(sec).padStart(2,'0')+' / 0:22';
      one('.film-query b').textContent=term;
      one('.film-top span').textContent=term?'Search results':pics?'Pictures':'Home';
      all('.film-side div').forEach((el,i)=>el.classList.toggle('chosen',!term&&i===(pics?4:0)));
      all('.film-item')[5].classList.toggle('featured',found||held);
      all('[data-compact]',film).forEach(el=>{
        const j=Number(el.dataset.compact);
        el.style.left=(pics?(j===0&&s>=16?609:220+j%2*166):191+j*148)+'px';
        el.style.top=(pics?34+Math.floor(j/2)*145:185)+'px';
      });
    }
  }
  function seek(time) {
    draw(Math.max(0,time));
    tracks.forEach(a=>a.currentTime=ms);
  }
  function tick() {
    draw(tracks[0].currentTime||0);
    if(ms>=duration-1) { seek(0);if(playing)tracks.forEach(a=>a.play()) }
    if(playing) raf=requestAnimationFrame(tick);
  }
  function controls() {
    clearTimeout(hideTimer);
    tour.classList.remove('clean');
    if(playing)hideTimer=setTimeout(()=>tour.classList.add('clean'),1650);
  }
  function play(on) {
    if(!on && playing) {
      // Capture the compositor's position even when the last animation frame ran late.
      seek(tracks[0].currentTime ?? ms);
    }
    playing=on;
    pause.setAttribute('aria-label',on?'Pause':'Play');
    pause.innerHTML=on?'<svg viewBox="0 0 20 20" width="18" aria-hidden="true" fill="currentColor"><path d="M4 3H8V17H4ZM12 3H16V17H12Z"/></svg>':'▶';
    cancelAnimationFrame(raf);
    if(on&&ms>=duration-1) seek(0);
    tracks.forEach(a=>on?a.play():a.pause());
    for(const a of film.getAnimations({subtree:true})) if(a instanceof CSSAnimation) on?a.play():a.pause();
    if(on)raf=requestAnimationFrame(tick);
    controls();
  }
  function fit(){
    if(tour.open)one('.cinema').style.transform='translate(-50%,-50%) scale('+Math.min(tour.clientWidth/1000,tour.clientHeight/728)+')';
  }
  function openTour(){
    if(tour.open)return;
    if(!tracks.length)build();
    tour.showModal();fit();seek(0);play(true);
  }
  tour.addEventListener('close',()=>{
    play(false);
    if(ownsFullscreen&&document.fullscreenElement)document.exitFullscreen().catch(()=>{});
    if(location.hash==='#tour')history.replaceState(null,'',location.pathname+location.search);
  });
  one('.exit-tour').onclick=()=>tour.close();
  pause.onclick=()=>play(!playing);
  function restart() {
    seek(0);
    play(true);
    clearTimeout(hideTimer);
    tour.classList.add('clean');
  }
  one('.replay').onclick=restart;
  scrub.oninput=()=>{const value=Number(scrub.value);play(false);seek(value*1000)};
  full.hidden=!document.fullscreenEnabled;
  full.onclick=async()=>{
    try { if(document.fullscreenElement) await document.exitFullscreen();else {await document.documentElement.requestFullscreen();ownsFullscreen=true} }
    catch { full.hidden=true }
  };
  document.addEventListener('fullscreenchange',()=>{if(!document.fullscreenElement)ownsFullscreen=false;fit();full.setAttribute('aria-label',document.fullscreenElement?'Exit full screen':'Full screen')});
  window.addEventListener('resize',fit);
  document.addEventListener('visibilitychange',()=>{if(document.hidden&&tour.open)play(false)});
  tour.onpointermove=controls;
  tour.onpointerdown=controls;
  tour.onkeydown=e=>{
    controls();
    if(e.ctrlKey||e.metaKey||e.altKey)return;
    if(e.key===' '){e.preventDefault();if(!e.repeat) play(!playing)}
    if(e.key==='r'||e.key==='R'){e.preventDefault();if(!e.repeat) restart()}
    if(e.key==='f'||e.key==='F')full.click();
    if(e.key==='Tab')play(false);
  };
  all('[data-tour]').forEach(btn=>{btn.hidden=false;btn.onclick=openTour});
  const hashTour=()=>{if(location.hash==='#tour')openTour();else if(tour.open)tour.close()};
  window.addEventListener('hashchange',hashTour);
  hashTour();
})();

