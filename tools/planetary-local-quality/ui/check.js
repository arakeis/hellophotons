(async()=>{
const $=s=>document.querySelector(s),wait=()=>Promise.resolve();
let count=0;const check=(condition,label)=>{if(!condition)throw Error('UI check failed: '+label);count++;};
await wait();
check(window.__LQ_READY__,'ready');$('[data-geometry]').value='mixed';$('[data-geometry]').dispatchEvent(new Event('change'));check(document.querySelectorAll('[data-node]').length===109,'actual two-size node count');
check($('[data-close]').textContent==='×','real close component');
$('[data-layer="0"]').click();await wait();check(document.querySelectorAll('[data-node]').length===22,'large-only mesh');check(window.__LQ_CHECKS__.size===80,'large patch');
let before=window.__LQ_CHECKS__.node;document.querySelector('[data-node][tabindex="0"]').dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',bubbles:true}));await wait();check(window.__LQ_CHECKS__.node!==before,'keyboard zone navigation');
const chosen=window.__LQ_CHECKS__.node;
check(document.activeElement?.dataset.node===String(chosen),'keyboard focus follows the region');
$('.mz-main [data-zoom]').click();check($('.mz-main [data-zoom]').getAttribute('aria-pressed')==='true','real zoom');$('.mz-main [data-zoom]').dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',bubbles:true}));$('.mz-main [data-zoom]').click();
$('[data-result]').click();check(!$('[data-summary]').hidden&&$('[data-inspection]').hidden,'summary');check($('[data-result]').hidden,'one main action');
$('[data-return]').click();await wait();check(!$('[data-inspection]').hidden&&window.__LQ_CHECKS__.node===chosen,'return preserves selected region');
$('[data-map]').click();check(document.querySelectorAll('[data-node]').length===0,'hide overlay');$('[data-map]').click();
for(const geo of ['.','sparse','wide','mixed','auto']){for(const capture of ['JUP','SAT','MARS']){
 $('[data-geometry]').value=geo;$('[data-geometry]').dispatchEvent(new Event('change'));$('[data-case]').value=capture;$('[data-case]').dispatchEvent(new Event('change'));await wait();
 const c=window.__LQ_DATA__[geo].captures[capture];check(document.querySelectorAll('[data-node]').length===c.nodes.length,'actual nodes '+geo+'/'+capture);check(window.__LQ_CHECKS__.kept===300,'actual kept frames '+geo+'/'+capture);
 for(const n of c.nodes){check(n.indices.includes(n.keepIndex-1),'kept example');check(!n.indices.includes(n.rejectIndex-1),'excluded example');}
}}
$('[data-close]').click();check($('.mz-dialog').hidden,'close');$('[data-reopen]').click();await wait();check(!$('.mz-dialog').hidden,'reopen');
$('[data-geometry]').value='mixed';$('[data-geometry]').dispatchEvent(new Event('change'));$('[data-case]').value='SAT';$('[data-case]').dispatchEvent(new Event('change'));await wait();
const c=window.__LQ_DATA__.mixed.captures.SAT;const central=c.nodes.filter(n=>n.layer===1).sort((a,b)=>Math.hypot(a.x-c.width/2,a.y-c.height/2)-Math.hypot(b.x-c.width/2,b.y-c.height/2))[0];document.querySelector('[data-node="'+central.id+'"]').dispatchEvent(new MouseEvent('click',{bubbles:true}));await wait();
$('.mz-examples').open=true;$('.mz-loupe [data-mode="split"]').click();
$('.pf-cut').dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowLeft',bubbles:true}));
check($('.pf-cut').getAttribute('aria-valuenow')==='48','real comparison slider keyboard control');
check(document.documentElement.scrollWidth<=innerWidth+1,'no page overflow');
console.log('MULTIZONE_UI_PASS',count,'checks; language',document.documentElement.lang);
const note=document.createElement('p');note.className='demo-note';note.textContent=count+' UI checks passed · '+document.documentElement.lang;document.body.append(note);
})().catch(error=>{console.error(error.stack);const p=document.createElement('p');p.textContent=error.message;p.style.color='red';document.body.prepend(p);});
