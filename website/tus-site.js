'use strict'

// Tuş walks along the top of the demo device and reacts to it:
// load sets the pace, pause puts him to sleep, a key press makes him hop.
document.addEventListener('DOMContentLoaded',()=>{
 const machine=document.querySelector('.machine'), mascot=document.createElement('canvas')
 mascot.id='tus';mascot.setAttribute('aria-hidden','true');machine.append(mascot)
 const reduce=matchMedia('(prefers-reduced-motion: reduce)'),refresh=document.querySelector('#refresh')
 const keys=[...machine.querySelectorAll('[data-mode]')], rates=[500,1000,2000,5000]
 let t=performance.now(),direction=1,x=.54,phase=0,hop=-1e4,hover=false,timer,last=t
 let blink=t+3000+Math.random()*3000
 function paint(){
 clearTimeout(timer)
 let now=performance.now(),dt=Math.min(180,now-last);last=now
 let paused=document.documentElement.classList.contains('paused'),still=reduce.matches
 const mode=keys.findIndex(k=>k.getAttribute('aria-pressed')==='true')
 const load=Math.min(1,Number(document.querySelector('#level').textContent.replace(',','.'))/[100,100,12,24][mode])
 const delay=Math.max(72,Math.round(160-65*load+18*Math.log2(rates[refresh.value]/1000)))
 const width=mascot.clientWidth,span=Math.max(0,machine.clientWidth-width-32)
 let p=10,f='normal',wait=delay
 const age=now-hop
 if(still){x=.54;f='happy'}
 else if(paused){p=14;f='zz'}
 else if(age<440){
 let j=Math.floor(age/74);p=[12,16,17,18,16,12][j];f=j===0?'half':'happy';wait=74
 }else if(hover){p=11;f='wink'}
 else{
 phase=(phase+dt/delay)%10;p=Math.floor(phase)
 x+=direction*dt/delay*width*.031/Math.max(span,1)
 if(x>=1||x<=0){direction*=-1;x=Math.min(1,Math.max(0,x))}
 if(now>=blink){f='blink';blink=now+3000+Math.random()*3000}
 else if(direction<0)f='left'
 }
 mascot.style.transform='translateX('+Math.round(16+span*x)+'px)'
 let s=Math.min(6,Math.round(width/56*devicePixelRatio*4)/4)
 let frame=window.tusSprite(s,p,f,Math.round(load*100))
 if(mascot.width!==frame.width){mascot.width=frame.width;mascot.height=frame.height}
 let g=mascot.getContext('2d');g.clearRect(0,0,frame.width,frame.height);g.drawImage(frame,0,0)
 mascot.dataset.pose=p;mascot.dataset.face=f;mascot.dataset.ms=delay
 if(!still&&!paused&&!hover&&!document.hidden&&!machine.classList.contains('idle'))timer=setTimeout(paint,wait)
 else if(hover&&age<440&&!still&&!paused)timer=setTimeout(paint,wait)
 }
 function jump(){if(!reduce.matches&&!machine.classList.contains('idle'))hop=performance.now();paint()}
 keys.forEach(k=>{k.addEventListener('click',jump);k.addEventListener('keydown',e=>{if(['Home','End','ArrowLeft','ArrowRight'].includes(e.key))jump()})})
 mascot.onpointerenter=e=>{if(e.pointerType==='mouse'){hover=true;paint()}}
 mascot.onpointerleave=()=>{hover=false;paint()}
 new MutationObserver(paint).observe(machine,{attributes:true,attributeFilter:['class']})
 new MutationObserver(paint).observe(refresh,{attributes:true,attributeFilter:['aria-valuetext']})
 reduce.addEventListener('change',paint);window.addEventListener('resize',paint)
 document.addEventListener('visibilitychange',paint)
 paint()
})
