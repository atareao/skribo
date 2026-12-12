// JS público mínimo (<3 KB): marca progressive enhancement sin dependencias.
document.addEventListener('DOMContentLoaded',function(){
  document.documentElement.dataset.enhanced='1';
  document.querySelectorAll('a[href^="http"]').forEach(function(a){
    if(a.hostname!==location.hostname){a.rel='noopener';a.target='_blank';}
  });
});
