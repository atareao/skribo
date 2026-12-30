// JS público mínimo (<3 KB): marca progressive enhancement sin dependencias.
document.addEventListener('DOMContentLoaded',function(){
  document.documentElement.dataset.enhanced='1';
  document.querySelectorAll('a[href^="http"]').forEach(function(a){
    if(a.hostname!==location.hostname){a.rel='noopener';a.target='_blank';}
  });
  // Nav atareao.es: hamburguesa móvil (≤781px) + sección actual.
  var t=document.querySelector('.menu-toggle'),n=document.getElementById('site-nav');
  if(t&&n){t.addEventListener('click',function(){var o=n.classList.toggle('is-open');t.setAttribute('aria-expanded',o?'true':'false');t.setAttribute('aria-label',o?'Cerrar menú':'Abrir menú');});}
  document.querySelectorAll('.site-nav a').forEach(function(a){
    var h=a.getAttribute('href');
    if(h&&h!=='/'&&location.pathname.indexOf(h)===0){a.classList.add('is-current');a.setAttribute('aria-current','page');}
  });
});
