'use strict';
const $=id=>document.getElementById(id);
const icons={book:'M12 6Q7 2 2 5V20Q7 17 12 21Q17 17 22 20V5Q17 2 12 6V21',index:'M2 7L12 2L22 7L12 12Z M2 12L12 17L22 12 M2 17L12 22L22 17',db:'M4 5c0-4 16-4 16 0s-16 4-16 0v14c0 4 16 4 16 0V5M4 12c0 4 16 4 16 0',tune:'M3 6h5m4 0h9M3 12h10m4 0h4M3 18h3m4 0h11M8 4h4v4H8zM13 10h4v4h-4zM6 16h4v4H6z',file:'M5 2h10l4 4v16H5zM14 2v6h5M9 12h6M9 16h6',pulse:'M2 12h5l3-9 4 18 3-9h5',plus:'M4 12h16M12 4v16',import:'M12 2v13m-5-5 5 5 5-5M4 16v5h16v-5',export:'M12 15V2m-5 5 5-5 5 5M4 16v5h16v-5'};
for(const el of document.querySelectorAll('i[data-icon]'))el.innerHTML='<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="'+icons[el.dataset.icon]+'"/></svg>';
const send=msg=>window.ipc.postMessage(JSON.stringify(msg));
let serial=0;
const pending=new Map();
function call(action,data={}){
 const id=++serial;
 return new Promise((ok,fail)=>{pending.set(id,{ok,fail});send({...data,action,id})})
}
window.reply=(id,res)=>{const waiter=pending.get(id);if(!waiter)return;pending.delete(id);res.error?waiter.fail(Error(res.error)):waiter.ok(res.value)};
const fresh=()=>({bases:[],mode:'reference',active:0,port:0,epf_dump:'',epf_sarif:'',epf_junit:'',index_dir:'',memory_dir:'',memory_id:'',memory_write:false,clean:true,project:'',console:'normal',debug:false,bodies:false,log:'',name:'onec',format:'standard'});
const blank=()=>({name:'',base:'',user:'',dump:'',timeout:30,max_mib:16,credential:'',password_env:''});
let cfg,meta,index=0,dirty=false,tab='sources',previewId=0,offset=0;
const point=()=>cfg.bases[index];
function message(s,bad=false){$('message').textContent=s;$('message').classList.toggle('bad',bad)}
function changed(value=true){
 dirty=value;send({action:'dirty',value});$('undo').disabled=!dirty;
 message(value?'Есть несохранённые изменения':'Настройки сохранены')
}
function bind(id,action){
 $(id).onclick=async()=>{
  try{await action()}catch(e){message(e.message,true)}
 }
}
function toggle(id,visible){$(id).hidden=!visible}
function list(){
 $('amount').textContent=cfg.bases.length;
 $('baseList').replaceChildren();$('single').replaceChildren();
 cfg.bases.forEach((b,i)=>{
  const el=document.createElement('button'),title=document.createElement('span'),sub=document.createElement('small');
  title.textContent=b.name||'Новая база';
  const enabled=cfg.mode==='multi'||(cfg.mode==='single'&&i===cfg.active);
  sub.textContent=(b.dump?(b.base?'HTTP + XML':'XML'):'HTTP')+(enabled?' · в конфигурации':'');
  title.append(sub);el.append(title);el.classList.toggle('selected',tab==='sources'&&index===i);
  el.onclick=()=>{if(canLeave()){index=i;edit();go('sources')}};
  $('baseList').append(el);$('single').add(new Option(b.name||'Новая база',i))
 });
 $('single').value=cfg.active;
 $('saveBases').disabled=!cfg.bases.length;
}
function canLeave(){
 if(!$('password').value)return true;
 if(!confirm('Пароль ещё не сохранён в Windows. Очистить введённый пароль?'))return false;
 $('password').value='';return true
}
function edit(){
 const b=point();
 toggle('empty',!b);toggle('details',!!b);
 $('password').value='';$('testStatus').textContent='';
 if(!b)return;
 $('notesKey').value=b.memory_id||'';$('bname').value=b.name;$('url').value=b.base;$('user').value=b.user;$('dump').value=b.dump;
 $('dbAccess').value=b.access==='full'?'full':'';$('timeout').value=b.timeout;$('max').value=b.max_mib;
 $('kind').value=b.dump?(b.base?'both':'xml'):'http';
 $('auth').value=b.credential?'vault':b.password_env?'env':'none';
 $('env').value=b.password_env;
 fields()
}
function fields(){
 const http=$('kind').value!=='xml',xml=$('kind').value!=='http',vault=$('auth').value==='vault';
 toggle('http',http);toggle('xml',xml);toggle('plain',/^http:/i.test($('url').value.trim()));
 toggle('vault',vault);toggle('envField',$('auth').value==='env');
 $('password').placeholder=point()?.credential?'Сохранён в Windows':'Введите пароль';
 $('forget').disabled=!point()?.credential;
 const included=cfg.mode==='multi'||cfg.mode==='single'&&cfg.active===index;
 $('scope').textContent=included?'База включена в конфигурацию клиента.':'База не включена в текущий запуск.';
 toggle('selectOnly',!included);toggle('selectAll',cfg.bases.length>1&&cfg.mode!=='multi');
}
function readBase(e){
 if(e?.target.id==='auth'&&$('auth').value==='env')cfg.clean=false;
 const b=point();if(!b)return;
 const http=$('kind').value!=='xml';
 const url=http?$('url').value.trim():'',user=http?$('user').value.trim():'';
 // Не переносим ссылку на пароль при смене сервера или логина.
 if(url!==b.base||user!==b.user||$('auth').value!=='vault'){
  b.credential='';$('password').value=''
 }
 b.memory_id=$('notesKey').value.trim();b.name=$('bname').value.trim();b.base=url;b.user=user;
 b.dump=$('kind').value==='http'?'':$('dump').value.trim();
 b.password_env=http&&$('auth').value==='env'?$('env').value.trim():'';
 b.access=http?$('dbAccess').value:'';
 b.timeout=http?Number($('timeout').value):30;b.max_mib=http?Number($('max').value):16;
 $('testStatus').textContent='';fields();list();changed()
}
function add(b){
 if(!canLeave())return;
 index=cfg.bases.length;cfg.bases.push(b);
 if(index===0&&cfg.mode==='reference'){cfg.active=0;cfg.mode='single'}
 edit();go('sources');changed();$('bname').focus();$('bname').select()
}
function reportTarget(){
 return cfg.mode==='single'?cfg.bases[cfg.active]:cfg.mode==='epf'?cfg:null
}
function analysisOptions(){
 const b=reportTarget(),single=cfg.mode==='single',multi=cfg.mode==='multi';
 const eligible=single?b?.dump:cfg.mode==='epf'?cfg.epf_dump:false;
 const hasDump=multi?cfg.bases.some(row=>row.dump):eligible;
 for(const id of ['index_dir','memory_dir','memory_id'])$(id).value=cfg[id]||'';
 $('indexHint').textContent=!hasDump?'Индекс не передаётся без выгрузки. Выберите источник в параметрах запуска.':cfg.index_dir?'Доступен поиск search_code с mode=fts. После правок обновите индекс через index_refresh.':cfg.clean?'Без каталога индекс хранится только в памяти.':'Если поле пусто, проверьте MCP_1C_INDEX_DIR в окружении клиента.';
 toggle('reportFields',!!eligible);
 $('reportHint').textContent=eligible?'Отчёты для подключения «'+(single?b.name:'EPF')+'».':multi?'Отчёты доступны в режиме одной базы. Сохранённые пути не попадут в bases.json.':'Выберите одну базу с выгрузкой XML или EDT либо EPF с выгрузкой.';
 for(const id of ['sarif','junit'])$(id).value=b?.[single?id:'epf_'+id]||'';
 toggle('keyBox',!single&&!multi);
 $('keyHint').textContent=multi?'Каждая база использует свой ключ из раздела «Подключения».':single?'Ключ из раздела «Подключения» — '+(b?.memory_id||b?.name||'не выбран'):'При включённой памяти укажите постоянный ключ.';
 $('memory_write').disabled=!cfg.memory_dir;
 $('memory_write').checked=!!cfg.memory_dir&&cfg.memory_write;
}
function launch(){
 analysisOptions();
 toggle('singleBox',cfg.mode==='single');toggle('epf',cfg.mode==='epf');
 $('modeInfo').textContent=({multi:'Клиент получает все перечисленные базы. Модель выбирает базу по имени.',single:'Только выбранное подключение. Имя базы в вызовах инструментов не требуется.',reference:'Без обращения к базе 1С. Доступны справка BSL и шаблоны форм.',epf:'Локальное сопряжение с уже запущенной обработкой.'})[cfg.mode];
 $('envHint').textContent=cfg.clean?'Используются только явно заданные источники.':'Клиент может передать адрес, дамп, логин и пароль через окружение. Проверьте переменные перед запуском.';
 $('bodies').disabled=!cfg.debug;$('bodies').checked=cfg.debug&&cfg.bodies;
 toggle('privacy',cfg.debug&&cfg.bodies);toggle('led',cfg.debug);
 $('project').disabled=!meta.project;document.querySelector('[data-pick=project]').disabled=!meta.project;
 if(!meta.project)$('projectInfo').textContent='В этой сборке нет функции project. Запись недоступна.';
}
const inputs=['mode','epf_dump','port','project','console','log','format','name'];
function populate(){
 inputs.forEach(k=>$(k).value=cfg[k]);
 $('clean').checked=cfg.clean;$('debugOn').checked=cfg.debug;$('bodies').checked=cfg.bodies;
 list();launch()
}
function readOptions(){
 for(const k of inputs)cfg[k]=$(k).value.trim();
 cfg.port=Number(cfg.port);cfg.active=Number($('single').value);
 cfg.clean=$('clean').checked;cfg.debug=$('debugOn').checked;cfg.bodies=cfg.debug&&$('bodies').checked;
 launch();list();changed();
 if(tab==='output')preview()
}
const titles={analysis:['Индекс и память','Поиск по выгрузкам, отчёты и локальные заметки'],manual:['Справка','Возможности, командная строка и инструменты MCP'],sources:['Подключения','Сервисы 1С, выгрузки XML и проекты EDT'],launch:['Параметры запуска','Настройки автономного сервера по stdio'],debug:['Диагностика','Настройки записи и просмотр локального журнала'],output:['Конфигурация','Подключение сервера к клиенту ИИ']};
function go(next){
 if(next!==tab&&!canLeave())return;
 tab=next;
 for(const el of document.querySelectorAll('section'))el.hidden=el.id!==tab;
 for(const el of document.querySelectorAll('[data-tab]'))el.classList.toggle('selected',el.dataset.tab===tab);
 [$('title').textContent,$('subtitle').textContent]=titles[tab];
 $('scroll').scrollTop=0;toggle('toOutput',tab!=='output');
 populate();fields();
 if(tab==='manual'){$('helpSearch').focus();$('helpSearch').select()}
 if(tab==='output')preview();
 if(tab==='debug')logs().catch(e=>message(e.message,true))
}
async function preview(){
 const id=++previewId;
 $('filename').textContent=cfg.format==='opencode'?'opencode.json':'mcp.json';
 $('copy').disabled=$('export').disabled=true;
 $('outputHint').textContent=cfg.mode==='multi'?'Список баз сохраняется отдельно на этом компьютере. При копировании редактор подготовит файл со снимком списка.':'Путь к программе указан для этого компьютера. Пароли в JSON не записываются.';
 try{
  const json=await call('preview',{settings:cfg});if(id!==previewId)return;
  $('preview').textContent=JSON.stringify(json,null,2);$('copy').disabled=$('export').disabled=false
 }catch(e){if(id===previewId)$('preview').textContent=e.message}
}
async function save(action='save'){
 if(point()&&$('kind').value!=='xml'&&$('auth').value==='env'&&!$('env').value.trim())throw Error('Укажите имя переменной пароля.');
 if($('password').value)throw Error('Сначала запишите пароль в Windows или очистите поле.');
 const snapshot=JSON.stringify(cfg);
 const result=await call(action,{settings:cfg});
 if(result===null)return false;
 if(snapshot!==JSON.stringify(cfg))return false;
 meta.settings=structuredClone(cfg);changed(false);
 if(action!=='save')message('Сохранено · '+result);
 return true
}
async function secret(remove){
 if(remove&&!confirm('Удалить пароль из Windows? Ранее сохранённые конфигурации с этим идентификатором потеряют доступ.'))return;
 const b=point(),id=await call(remove?'forget':'secret',{base:b,password:$('password').value});
 b.credential=id;$('password').value='';if(remove)$('auth').value='none';
 fields();changed();message(remove?'Пароль удалён из Windows':'Пароль записан. Сохраните настройки подключения.')
}
let logRequest=0;
async function logs(start=0,report=false){
 const n=++logRequest;
 const result=await call(report?'report':'events',{log:cfg.log,baseName:$('logBase').value,tool:$('logTool').value,level:$('level').value,search:$('find').value.trim(),offset:start});
 if(n!==logRequest||!result)return;
 if(report){message('Экспорт · '+result);return}
 offset=start;
 for(const [key,values] of [['logBase',result.bases],['logTool',result.tools]]){
  const el=$(key),old=el.value;el.length=1;
  for(const name of values)if(name)el.add(new Option(name,name));
  if(values.includes(old))el.value=old
 }
 $('events').replaceChildren();
 for(const r of result.rows){
  const item=document.createElement('details'),head=document.createElement('summary'),pre=document.createElement('pre');
  head.textContent=[new Date(r.time).toLocaleString('ru-RU'),r.level,r.base,r.tool,r.ms+' мс'].join(' · ');
  pre.textContent=r.detail;item.append(head,pre);$('events').append(item)
 }
 $('count').textContent=result.rows.length?(start+1)+'–'+(start+result.rows.length)+' из '+result.total:'Записей нет';
 $('prev').disabled=!start;$('next').disabled=start+result.rows.length>=result.total;$('report').disabled=!result.total
}
function restore(){
 cfg=structuredClone(meta.settings||fresh());index=Math.min(cfg.active,Math.max(0,cfg.bases.length-1));
 edit();go(tab);changed(false);message('Настройки на этом компьютере')
}
async function init(){
 $('installSelected').onclick=()=>pickOneC(()=>call('installed'),data=>call('install',data),null,point().name.trim());
 $('installed').onclick=()=>canLeave()&&pickOneC(()=>call('installed'),data=>call('install',data),rows=>{
  const names=[...cfg.bases,...rows].map(b=>b.name.trim().toLowerCase());
  if(new Set(names).size!==names.length)throw Error('Укажите уникальные названия баз');
  index=cfg.bases.length;
  cfg.bases.push(...rows.map(r=>({...blank(),name:r.name,base:r.url,dump:r.dump})));
  cfg.active=index;cfg.mode=cfg.bases.length>1?'multi':'single';edit();go('sources');changed()
 });
 meta=await call('load');
 $('location').textContent=meta.file;$('log').placeholder=meta.log;$('version').textContent='v'+meta.version+' · Win64';
 restore();
 for(const el of document.querySelectorAll('[data-tab]'))el.onclick=()=>go(el.dataset.tab);
 for(const el of document.querySelectorAll('[data-pick]'))el.onclick=async()=>{
  try{const id=el.dataset.pick,v=await call(['log','sarif','junit'].includes(id)?id:'folder');if(v){$(id).value=v;$(id).dispatchEvent(new Event('input'))}}
  catch(e){message(e.message,true)}
 };
 for(const id of ['index_dir','memory_dir','memory_id','memory_write','sarif','junit'])$(id).oninput=()=>{
  const el=$(id),pos=el.selectionStart;
  if(id==='sarif'||id==='junit')reportTarget()[cfg.mode==='single'?id:'epf_'+id]=el.value.trim();
  else cfg[id]=el.type==='checkbox'?el.checked:el.value.trim();
  if(!cfg.memory_dir)cfg.memory_write=false;
  const raw=el.value;analysisOptions();
  if(pos!==null){el.value=raw;el.setSelectionRange(pos,pos)}
  changed()
 };
 for(const el of document.querySelectorAll('#details input:not(#password),#details select'))el.oninput=readBase;
 $('password').oninput=()=>changed();
 for(const k of [...inputs,'clean','single','debugOn','bodies'])$(k).oninput=readOptions;
 for(const k of ['logBase','logTool','level'])$(k).onchange=()=>logs().catch(e=>message(e.message,true));
 let timer;$('find').oninput=()=>{clearTimeout(timer);timer=setTimeout(()=>logs().catch(e=>message(e.message,true)),300)};
 bind('selectOnly',()=>{cfg.mode='single';cfg.active=index;go('sources');changed()});
 bind('selectAll',()=>{cfg.mode='multi';go('sources');changed()});
 bind('toOutput',()=>go('output'));bind('reference',()=>{cfg.mode='reference';go('output');changed()});
 bind('first',()=>add(blank()));bind('add',()=>add(blank()));
 bind('duplicate',()=>add({...point(),name:point().name+' · копия',sarif:'',junit:'',memory_id:'',credential:'',password_env:''}));
 bind('remove',()=>{
  if(!confirm('Удалить подключение из редактора? Файлы базы, снимки и пароли в Windows сохранятся.'))return;
  cfg.bases.splice(index,1);
  if(cfg.active>index)cfg.active--;else if(cfg.active===index){cfg.active=0;if(cfg.mode==='single')cfg.mode='reference'}
  if(!cfg.bases.length&&cfg.mode==='multi')cfg.mode='reference';
  index=Math.max(0,index-1);edit();go('sources');changed()
 });
 bind('import',async()=>{
  if(!canLeave())return;
  const rows=await call('import');if(!rows?.length)return;
  if(cfg.bases.length&&!confirm('Заменить список баз в редакторе? Конфигурации клиентов не изменятся.'))return;
  cfg.bases=rows;index=cfg.active=0;cfg.mode=rows.length===1?'single':'multi';
  if(rows.some(b=>b.password_env))cfg.clean=false;
  edit();go('sources');changed()
 });
 bind('setPassword',()=>secret(false));bind('forget',()=>secret(true));
 bind('test',async()=>{
  const b=point(),snapshot=JSON.stringify(b);$('test').disabled=true;$('testStatus').textContent='Проверка…';
  try{const result=await call('check',{base:b,password:$('password').value});if(point()===b&&JSON.stringify(b)===snapshot)$('testStatus').textContent=result}
  catch(e){if(point()===b&&JSON.stringify(b)===snapshot)$('testStatus').textContent=e.message}
  finally{$('test').disabled=false}
 });
 bind('refresh',()=>logs());bind('report',()=>logs(0,true));bind('prev',()=>logs(Math.max(0,offset-25)));bind('next',()=>logs(offset+25));
 bind('undo',()=>{if(confirm('Вернуть последние сохранённые настройки?'))restore()});
 bind('save',()=>save());bind('saveBases',()=>save('bases'));bind('export',()=>save('export'));
 bind('copy',async()=>{
  if(!await save())return;
  const area=document.createElement('textarea');area.value=$('preview').textContent;
  document.body.append(area);area.select();const ok=document.execCommand('copy');area.remove();
  message(ok?'JSON скопирован':'Выделите текст предварительного просмотра и нажмите Ctrl+C',!ok)
 });
 document.addEventListener('keydown',async e=>{
  if(e.ctrlKey&&e.code==='KeyS'){e.preventDefault();await $('save').onclick();return}
  if(e.key!=='Enter'||e.isComposing)return;
  if(e.ctrlKey){e.preventDefault();try{if(await save())send({action:'close'})}catch(err){message(err.message,true)}return}
  if(!e.target.matches('input,select'))return;
  e.preventDefault();
  const fields=[...document.querySelectorAll('input,select')].filter(el=>!el.disabled&&el.getClientRects().length);
  fields[(fields.indexOf(e.target)+1)%fields.length]?.focus()
 });
 setupManual(await call('manual'));
 if(window.testMode)await smoke()
}
init().catch(e=>{message(e.message,true);if(window.testMode)send({action:'complete',error:e.message})});
/*WINDOW_TEST*/
