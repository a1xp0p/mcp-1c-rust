'use strict';
function setupManual({guide,tools}){
 const search=$('helpSearch'),group=$('helpGroup'),results=$('helpResults');
 const entries=[];
 let category='';
 for(const line of guide.split(/\r?\n/)){
  if(line.startsWith('# ')){category=line.slice(2);continue}
  if(!line.trim())continue;
  const [title,body,sample]=line.split('|');
  entries.push({category,title,body,sample})
 }
 for(const line of tools.split(/\r?\n/)){
  if(line.startsWith('## '))category=line.slice(3);
  if(!line.startsWith('| '+String.fromCharCode(96)))continue;
  const [,title,args,body]=line.split('|').map(v=>v.replaceAll(String.fromCharCode(96),'').trim());
  entries.push({category:category==='Шаблоны для ИИ'?category:'MCP · '+category,title,body,sample:args?'Аргументы  '+args:''})
 }
 for(const name of new Set(entries.map(e=>e.category)))group.add(new Option(name,name));
 const norm=s=>s.toLowerCase().replaceAll('ё','е');
 function render(){
  const terms=norm(search.value.trim()).split(/\s+/).filter(Boolean);
  const hits=entries.filter(e=>{
   const text=norm(Object.values(e).join(' '));
   return (!group.value||e.category===group.value)&&terms.every(t=>text.includes(t))
  });
  const fragment=document.createDocumentFragment();
  function element(tag,text){
   const el=document.createElement(tag),value=norm(text);
   let pos=0;
   while(pos<text.length&&terms.length){
    let start=text.length,len=0;
    for(const term of terms){
     const n=value.indexOf(term,pos);
     if(n>=0&&(n<start||n===start&&term.length>len)){start=n;len=term.length}
    }
    if(!len)break;
    const mark=document.createElement('mark');
    mark.textContent=text.slice(start,start+len);
    el.append(text.slice(pos,start),mark);pos=start+len
   }
   el.append(text.slice(pos));return el
  }
  let previous='';
  for(const entry of hits){
   if(entry.category!==previous){
    previous=entry.category;fragment.append(element('h2',previous))
   }
   const item=document.createElement('article');
   item.append(element('h3',entry.title),element('p',entry.body));
   if(entry.sample)item.append(element('code',entry.sample));
   fragment.append(item)
  }
  if(!hits.length)fragment.append(element('p','Ничего не найдено. Попробуйте другое слово или сбросьте фильтр раздела.'));
  results.replaceChildren(fragment);
  $('helpCount').textContent='Найдено '+hits.length+' из '+entries.length;
  $('scroll').scrollTop=0
 }
 function open(query){
  go('manual');if(tab!=='manual')return;
  if(query!==undefined){group.value='';search.value=query;render()}
  search.focus();search.select()
 }
 $('helpReset').onclick=()=>open('');
 search.oninput=()=>{group.value='';render()};
 group.onchange=render;
 for(const btn of document.querySelectorAll('[data-guide]'))btn.onclick=()=>open(btn.dataset.guide);
 document.addEventListener('keydown',e=>{
  if(e.key==='F1'||(e.ctrlKey&&e.code==='KeyF'&&tab==='manual')){e.preventDefault();open()}
  if(e.key==='Escape'&&tab==='manual'){e.preventDefault();open('')}
 });
 render()
}
