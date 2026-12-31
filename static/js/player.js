// Player de podcast compartido (listado + detalle). Se carga sólo en
// páginas podcast. El toggle de tarjetas vive en public.js; aquí van los
// controles del <audio>: play/pausa, progreso (clic para saltar), tiempo,
// velocidad, skip ±30 s y volumen/silencio.
(function(){
function fmt(t){if(!isFinite(t)||t<0)t=0;var m=t/60|0,s=t%60|0;return m+':'+(s<10?'0':'')+s;}
function bind(c){
  var a=c.querySelector('audio');if(!a||c.dataset.bound)return;c.dataset.bound='1';
  var play=c.querySelector('.podcast-play-btn,.podcast-play-pause');
  var bar=c.querySelector('.podcast-progress-bar');
  var fill=c.querySelector('.podcast-progress-filled');
  var cur=c.querySelector('.podcast-current-time');
  var dur=c.querySelector('.podcast-duration');
  var td=c.querySelector('.podcast-time-display');
  function icon(){if(!play)return;var p=a.paused;play.setAttribute('data-playing',p?'false':'true');play.setAttribute('aria-label',p?'Reproducir':'Pausar');}
  if(play)play.addEventListener('click',function(){if(a.paused)a.play();else a.pause();});
  a.addEventListener('play',icon);a.addEventListener('pause',icon);
  a.addEventListener('loadedmetadata',function(){if(dur)dur.textContent=fmt(a.duration);if(td)td.textContent=fmt(a.currentTime)+' / '+fmt(a.duration);});
  a.addEventListener('timeupdate',function(){
    if(bar&&fill&&a.duration)fill.style.width=(a.currentTime/a.duration*100)+'%';
    if(cur)cur.textContent=fmt(a.currentTime);
    if(td)td.textContent=fmt(a.currentTime)+' / '+fmt(a.duration);
  });
  if(bar)bar.addEventListener('click',function(e){var r=bar.getBoundingClientRect();if(a.duration)a.currentTime=(e.clientX-r.left)/r.width*a.duration;});
  var bk=c.querySelector('.podcast-backward'),fw=c.querySelector('.podcast-forward');
  if(bk)bk.addEventListener('click',function(){a.currentTime=Math.max(0,a.currentTime-30);});
  if(fw)fw.addEventListener('click',function(){if(a.duration)a.currentTime=Math.min(a.duration,a.currentTime+30);});
  var sp=c.querySelector('.podcast-speed');
  if(sp)sp.addEventListener('change',function(){a.playbackRate=parseFloat(sp.value)||1;});
  var mu=c.querySelector('.podcast-mute');
  function mute(){if(!mu)return;mu.setAttribute('data-muted',a.muted?'true':'false');mu.setAttribute('aria-pressed',a.muted?'true':'false');}
  if(mu)mu.addEventListener('click',function(){a.muted=!a.muted;mute();});
  var vo=c.querySelector('.podcast-volume');
  if(vo)vo.addEventListener('input',function(){a.volume=vo.value/100;if(vo.value>0&&a.muted){a.muted=false;mute();}});
}
function init(){document.querySelectorAll('.atareao-podcast-player,.podcast-player-container').forEach(bind);}
if(document.readyState==='loading')document.addEventListener('DOMContentLoaded',init);else init();
})();