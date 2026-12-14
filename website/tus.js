'use strict'

// Tuş, the Windows Stats mascot. Same drawing as tools/mascot/tus.js in the app
// repository; only sprite() is exposed.
;(() => {
const $ = document, pi = Math.PI
let c,S
function canvas(w,h){let a=$.createElement('canvas');a.width=w;a.height=h;c=a.getContext('2d');S=1;return a}
function gradient(x,y,X,Y,...colors){let g=c.createLinearGradient(x,y,X,Y);colors.forEach((v,i)=>g.addColorStop(i/(colors.length-1),v));return g}
function box(x,y,w,h,r,color){c.fillStyle=color;c.beginPath();c.roundRect(x,y,w,h,r);c.fill()}
function poly(col,...points){c.fillStyle=col;c.beginPath();for(let i=0;i<points.length;i+=2)c.lineTo(points[i],points[i+1]);c.closePath();c.fill()}
function disk(x,y,r,col){box(x-r,y-r,r*2,r*2,r,col)}
function glow(blur=0,col='transparent',y=0){c.shadowBlur=blur*S;c.shadowColor=col;c.shadowOffsetY=y*S}
function pivot(x,y,a,fn){c.save();c.translate(x,y);c.rotate(a);fn();c.restore()}
function shade(x,y,w,h,a){c.save();c.translate(x,y);c.scale(w,h);let g=c.createRadialGradient(0,0,0,0,0,1);g.addColorStop(0,'rgba(18,15,10,'+a+')');g.addColorStop(1,'#15140e00');disk(0,0,1,g);c.restore()}
function glass(x,y,w,h,r){
box(x-.72,y-.78,w+1.44,h+1.65,r+.6,gradient(x,y,x,y+h,'#696964','#ababaa','#fff'))
box(x,y,w,h,r,'#0e0e0d')
box(x+.25,y+.4,w-.5,h-.7,r-.2,gradient(x,y,x+w,y+h*.5,'#252524','#1e1e1c','#171717','#161616'))
c.save();c.clip();box(x,y,w,h*.18,0,gradient(x,y,x,y+h*.18,'#000b','#0000'))
poly('#ffffff0b',x,y,x+w*.34,y,x+w*.12,y+h,x,y+h)
poly('#ffffff06',x+w*.37,y,x+w*.44,y,x+w*.22,y+h,x+w*.15,y+h)
c.restore()}
function screw(x,y,r){
disk(x,y+.1*r,r*1.15,'#fffe');disk(x,y,r*1.06,'#777871')
disk(x,y,r,gradient(x-r,y-r,x+r,y+r,'#fff','#9a9a95','#eee'))
pivot(x,y,x>25?-.6:.7,()=>{box(-r*.72,0,r*1.44,r*.27,0,'#fff9');box(-r*.72,-r*.16,r*1.44,r*.27,0,'#54544e')})}
function dial(x,y,r,angle){
glow(r*.35,'#0009',r*.26);disk(x,y,r*1.07,'#171714');glow()
for(let i=0;i<64;i++)pivot(x,y,i*pi/32,()=>box(-r*.02,-r,r*.04,r*.21,0,'#777772'))
disk(x,y,r*.9,gradient(x-r,y-r,x+r,y+r,'#81817a','#181818','#444'))
disk(x,y,r*.85,gradient(x-r,y-r,x+r,y+r,'#555550','#272726','#151514'))
if(angle!=null)pivot(x,y,angle,()=>box(-r*.074,-r*.82,r*.148,r*.51,r*.02,'#ff5c21'))}
function key(x,y,w,h,orange){
let grad=(...a)=>gradient(x,y,x,y+h,...a)
box(x-.32,y-.22,w+.64,h+1.1,1,'#363633')
box(x,y+.6,w,h,.8,orange?'#ad3109':'#81817b')
box(x,y,w,h,.8,orange?grad('#ffcf9f','#ff732a','#da3908'):grad('#fff','#dfdfdc','#a1a19c'))
box(x+.18,y+.22,w-.36,h-.49,.63,orange?grad('#ff8a47','#ff5316'):grad('#fff','#e4e4df'))}

// Pose = body top, lateral shift, left/right boot x, sole y and pitch.
const poses=[
 [6,1,26,37,-.20,28,36,.38],[7,1,24,37,0,29,34,.52],
 [6,0,21,37,0,32,32,.27],[5,0,18,37,.08,37,32,-.13],[5,1,15,37,.22,40,34,-.32],
 [6,1,14,36,.38,40,37,-.20],[7,1,15,34,.52,38,37,0],
 [6,0,18,32,.27,35,37,0],[5,0,23,32,-.13,32,37,.08],[5,1,26,34,-.32,29,37,.22],
 [6,0,18,37,0,36,37,0],[5,0,18,37,0,36,37,0],[7,0,18,37,0,36,37,0],
 [9,0,17,37,-.12,37,37,.12],[11,0,15,37,-.32,39,37,.32],
 [3,0,19,37,-.18,35,37,.18],[4,0,17,35,-.18,37,35,.18],
 [3,0,15,33,-.3,39,33,.3],[3,0,16,32,-.36,38,32,.36],[6,-1,18,37,0,36,37,0]]
function boot(x,y,a,hip,top){
 shade(x,37.4,7+(37-y)*.6,1.7,.63-(37-y)*.085)
 const length=Math.hypot(x-hip,y-2-top)
 pivot(hip,top,Math.atan2(hip-x,y-2-top),()=>{
 box(-1.75,-1,3.5,length+1,.6,gradient(-2,0,2,0,'#242423','#63645e','#393935'))})
 pivot(x,y-2.3,a,()=>{
 box(-4.6,-2,9.2,4.4,1.85,'#333431')
 box(-4.3,-1.95,8.6,3,1.5,gradient(0,-2,0,1,'#fff','#dadbd4','#81817c'))
 box(-3.45,.87,6.9,1.19,.52,'#ff6222')})
}
function body(n){
 const [y,x,l,b,a,r,d,t]=poses[n]
 shade(27,37,21,2.9,n>=16&&n<=18?.15:.32)
 boot(l-(n<10?3:0),b,a,20+x,y+20);boot(r+(n<10?3:0),d,t,34+x,y+20)
 c.save();c.translate(x,y)
 key(15,-2.25,9,3,true)
 box(8,-.28,38,24.15,4.7,'#62635f')
 box(8.4,1,37.2,22.2,4.35,gradient(8,0,46,0,'#898983','#c4c5be','#adaea6','#75756d'))
 box(8.35,0,37.3,22,4.25,gradient(8,0,43,17,'#fff','#f6f6ef','#93948b'))
 box(9,.7,36,20.4,3.7,gradient(13,0,25,23,'#fafaf7','#e4e4de','#c6c7c1'))
 glass(16,2,28,15,2.9)
 dial(12,8.5,3.85,null)
 for(let i=0;i<3;i++)for(let j=0;j<3;j++)disk(10.5+i*1.5,14+j*1.45,.46,'#50514c')
 for(let i=0;i<2;i++)screw(11.8+i*30.6,19.5,.9)
 for(let i=0;i<3;i++)key(16.5+i*5.35,18.3,4.2,1.82,false)
 for(let i=0;i<6;i++)disk(34+i*1.23,19.5,.38,'#60615b')
 c.restore()
}
const faces=['normal','left','right','half','blink','tired','yawn','deep','shut','z','zz','stretch','wow','hot','fire','alarm','static','noise','lost','dark','happy','up','down','wink']
function face(n){
 const f=faces[n],is=(...names)=>names.includes(f)
 function led(x,y,rows,alpha=1){
 c.save();c.globalAlpha=alpha
 rows.forEach((row,j)=>[...row].forEach((v,i)=>{
 if(v==='.')return
 const xx=Math.round((x+i)*S), yy=Math.round((y+j)*S)
 const gap=S>=3?.32:0
 glow(1.45,'#ff541680')
 c.fillStyle=j===0?'#ffb477':j<3?'#ff802f':'#ff5919'
 c.fillRect(xx+gap,yy+gap,Math.round((x+i+1)*S)-xx-gap*2,Math.round((y+j+1)*S)-yy-gap*2)
 glow()
 }));c.restore()
 }
 if(is('static','noise')){
 for(let i=0;i<42;i++)led(1+(i*11+n*i*i)%21,1+((i*7+n*3)%10),[i%3?'#':'##'],.18+i%5*.13)
 return}
 if(is('lost','dark')){
 for(let i=0;i<3;i++)led(2+i*3,8-i*3,Array(2+i*3).fill('##'),is('dark')?.40:.87)
 led(14,3,['##...##','.##.##.','..###..','...#...','..###..','.##.##.','##...##'])
 return}
 let dx=is('left')?-2:is('right')?2:0
 let hot=is('hot','fire'),sleep=is('z','zz')
 for(let j=0;j<2;j++){
 let x=3+13*j+dx-(hot||sleep?j*3+1:0), y=is('up')?1:is('down')?4:2
 let rows=['.###.','#####','#####','#####','#####','.###.']
 if(is('half','tired')){rows=['#####','#####','.###.'];y=5}
 if(is('blink','shut','deep')||is('wink')&&j){rows=['#####'];y=6}
 if(sleep){rows=['#...#','.###.'];y=6}
 if(is('happy','stretch')){rows=['.###.','##.##','#...#'];y=3}
 if(hot){rows=j?['..##','.##.','##..','.##.','..##']:['##..','.##.','..##','.##.','##..'];y=3}
 if(is('wow','alarm')){rows=['.##.','####','####','####','####','####','.##.'];y=1}
 led(x,y,rows)
 }
 if(sleep){led(8,9,['###']);led(18,is('z')?3:1,['#####','...#.','..#..','.#...','#####'],is('z')?.72:1);return}
 if(hot){led(8,8,['.##.','#..#','.##.']);led(18,1,['.###.','.#.#.','.#.#.',is('fire')?'.###.':'.#.#.','.###.','#####','#####','#####','.###.']);return}
 if(is('deep'))led(9,6,['.###.','##.##','#...#','##.##','.###.'])
 else if(is('yawn','wow','alarm'))led(10,8,['.##.','#..#','.##.'])
 else if(is('shut','tired'))led(10,9,['####'])
 else led(10+dx,8,['#..#','.##.'])
}
// Rasterize mechanical parts at 4x sampling. LED boundaries snap to device pixels.
function tile(s,n,lcd=false){
 let w=(lcd?24:56)*s,h=(lcd?12:40)*s
 if(lcd){let a=canvas(w,h);S=s;face(n);return a}
 let big=canvas(w*4,h*4);S=s*4;c.scale(S,S);body(n)
 let a=canvas(w,h);c.imageSmoothingQuality='high';c.drawImage(big,0,0,w,h);return a
}
const cache=new Map()
function sprite(s,p,f,cpu=24){
 const get=(n,lcd)=>{let k=[s,n,lcd].join();if(!cache.has(k))cache.set(k,tile(s,n,lcd));return cache.get(k)}
 const b=get(p,false),e=get(faces.indexOf(f),true)
 const a=canvas(56*s,40*s),[y,x]=poses[p]
 c.drawImage(b,0,0);c.drawImage(e,Math.round((18+x)*s),Math.round((3+y)*s))
 c.scale(s,s)
 let angle=(-126+2.52*cpu+(p<10?[0,5,2,-3,-4][p%5]:0))*pi/180
 pivot(12+x,8.5+y,angle,()=>box(-.51,-3.16,1.02,2.46,.35,'#ff7029'))
 return a
}
window.tusSprite = sprite
})()
