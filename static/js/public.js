// JS público mínimo (<3 KB): progressive enhancement sin dependencias.
document.addEventListener('DOMContentLoaded',function(){
  document.documentElement.dataset.enhanced='1';
  document.querySelectorAll('a[href^="http"]').forEach(function(a){
    if(a.hostname!==location.hostname){a.rel='noopener';a.target='_blank';}
  });
  // Toggle de tema (paridad atareao.es real): alterna data-theme y persiste
  // en cookie + localStorage (el script pre-paint de base.html lo resuelve).
  var root=document.documentElement,tt=document.querySelector('.nav-theme-toggle');
  if(tt){tt.addEventListener('click',function(){
    var t=root.getAttribute('data-theme')==='dark'?'light':'dark';
    root.setAttribute('data-theme',t);
    try{
      document.cookie='atareao-theme='+t+';path=/;max-age=31536000;samesite=Lax';
      localStorage.setItem('atareao-theme',t);
    }catch(e){}
  });}
  // Nav: marca la sección actual (paridad real: .is-active + aria-current).
  document.querySelectorAll('.nav-link').forEach(function(a){
    var h=a.getAttribute('href');
    if(h&&h!=='/'&&location.pathname.indexOf(h)===0){a.classList.add('is-active');a.setAttribute('aria-current','page');}
  });
  // Buscador: en táctil se abre/cierra con tap (en escritorio lo resuelve CSS
  // con :hover/:focus-within).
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
  // Player inline de tarjetas (paridad real): el toggle muestra/oculta el
  // contenedor (el <audio> ya viene en el HTML con preload="metadata"; los
  // controles play/pausa/progress llegan en fase 3, compartidos con detalle).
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
});