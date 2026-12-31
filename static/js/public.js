// JS público (<3 KB): progressive enhancement sin dependencias.
document.addEventListener('DOMContentLoaded',function(){
  document.documentElement.dataset.enhanced='1';
  // Externos: noopener + _blank.
  document.querySelectorAll('a[href^="http"]').forEach(function(a){
    if(a.hostname!==location.hostname){a.rel='noopener';a.target='_blank';}
  });
  // Toggle de tema (cookie + localStorage).
  var root=document.documentElement,tt=document.querySelector('.nav-theme-toggle');
  if(tt){tt.addEventListener('click',function(){
    var t=root.getAttribute('data-theme')==='dark'?'light':'dark';
    root.setAttribute('data-theme',t);
    try{document.cookie='atareao-theme='+t+';path=/;max-age=31536000;samesite=Lax';localStorage.setItem('atareao-theme',t);}catch(e){}
  });}
  // Nav: sección actual.
  document.querySelectorAll('.nav-link').forEach(function(a){
    var h=a.getAttribute('href');
    if(h&&h!=='/'&&location.pathname.indexOf(h)===0){a.classList.add('is-active');a.setAttribute('aria-current','page');}
  });
  // Buscador táctil: tap abre/cierra.
  var s=document.querySelector('.nav-item--search'),sb=document.querySelector('.nav-search-toggle');
  if(s&&sb){
    sb.addEventListener('click',function(e){
      e.stopPropagation();
      var o=s.classList.toggle('search-open');
      sb.setAttribute('aria-expanded',o?'true':'false');
      if(o){var i=s.querySelector('.nav-search-input');if(i)i.focus();}
    });
    document.addEventListener('click',function(e){
      if(!s.contains(e.target)){s.classList.remove('search-open');sb.setAttribute('aria-expanded','false');}
    });
  }
  // Player inline: muestra/oculta.
  document.querySelectorAll('.toggle-player-btn').forEach(function(b){
    b.addEventListener('click',function(){
      var c=document.getElementById('player-container-'+b.getAttribute('data-post-id'));
      if(!c)return;
      var o=c.style.display==='none';
      c.style.display=o?'block':'none';
      b.setAttribute('aria-expanded',o?'true':'false');
      b.setAttribute('aria-label',o?'Ocultar reproductor':'Mostrar reproductor');
    });
  });
  // Back-to-top.
  var bt=document.getElementById('back-to-top');
  if(bt){
    addEventListener('scroll',function(){bt.classList.toggle('show',scrollY>400);},{passive:true});
    bt.addEventListener('click',function(){scrollTo({top:0,behavior:'smooth'});});
  }
  // Share nativo + toast.
  function toast(m){var t=document.createElement('div');t.className='share-toast';t.textContent=m;document.body.appendChild(t);setTimeout(function(){t.remove();},2200);}
  document.querySelectorAll('.share-btn-native').forEach(function(b){
    b.addEventListener('click',function(){
      var d={title:b.getAttribute('data-title')||document.title,url:b.getAttribute('data-url')||location.href};
      if(navigator.share){navigator.share(d).catch(function(){});}
      else if(navigator.clipboard){navigator.clipboard.writeText(d.url).then(function(){toast('Enlace copiado');},function(){});}
    });
  });
});