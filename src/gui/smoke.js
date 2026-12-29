// Самопроверка в отдельном каталоге, без доступа к паролям рабочего пользователя.
async function smoke(){
 const assert=(ok,why)=>{if(!ok)throw Error(why)};
 const input=(key,v)=>{const el=$(key);if(el.type==='checkbox')el.checked=v;else el.value=v;el.dispatchEvent(new Event('input'))};
 assert(!cfg.debug&&!cfg.bodies&&cfg.mode==='reference','default');
 await $('first').onclick();
 input('bname','Учебная');input('url','http://127.0.0.1:8082/demo/hs/mcp-1c');
 input('kind','both');input('dump','C:/Demo/XML');
 input('timeout','48');input('max','64');
 assert(!$('plain').hidden&&point().timeout===48&&point().max_mib===64,'http');
 go('analysis');input('index_dir','C:/Private/Index');input('memory_dir','C:/Private/Notes');input('memory_write',true);
 assert(!$('reportFields').hidden,'reports');
 input('sarif','C:/Demo/report.sarif');
 go('manual');input('helpSearch','--INDEX-DIR');
 assert($('helpResults').textContent.includes('FTS5')&&$('helpResults').querySelector('mark'),'flag help');
 input('helpSearch','изменение карточек xyz');assert(!$('helpResults').querySelector('article'),'no match');
 input('helpSearch','find_call_path');assert($('helpResults').textContent.includes('Цепочка'),'tool help');
 input('helpSearch','полнотекстового поиска');assert($('helpResults').textContent.includes('разработки'),'overview');
 $('helpReset').click();assert($('helpResults').querySelectorAll('article').length>120,'catalog');
 go('analysis');assert($('sarif').value==='C:/Demo/report.sarif','restore report');input('sarif','');
 go('output');await preview();
 const args=JSON.parse($('preview').textContent).mcpServers.onec.args;
 assert(args.includes('--memory-write')&&args.includes('--memory-id')&&args.includes('--index-dir'),'single options');
 go('sources');
 await $('add').onclick();input('bname','Архив');input('kind','xml');input('dump','C:/Demo/Archive');
 await $('selectAll').onclick();
 assert(cfg.mode==='multi','выбор всех баз');go('analysis');assert($('reportFields').hidden,'multi reports');
 go('launch');input('mode','multi');go('debug');
 input('debugOn',true);input('bodies',true);input('console','verbose');
 go('output');input('format','vscode');await preview();
 const data=JSON.parse($('preview').textContent);
 assert(!data.servers.onec.args.includes('--memory-id')&&data.servers.onec.args.includes('--memory-dir'),'multi memory');
 assert(data.servers.onec.args.includes('--debug-json')&&data.servers.onec.args.includes('--bases'),'preview');
 await save();
 const stored=await call('load');
 assert(stored.settings.bases.length===2&&stored.settings.debug,'restore');
 input('format','opencode');await preview();
 assert(JSON.parse($('preview').textContent).mcp.onec.command[0]===meta.exe,'opencode');
 input('format','standard');await preview();
 assert(JSON.parse($('preview').textContent).mcpServers.onec.args.includes('--verbose'),'standard');
 let imported;
 await pickOneC(()=>({entries:[{name:'Демо',kind:'web',target:'https://example.org',url:'https://example.org/hs/mcp-1c'}],platforms:['demo']}),()=>{throw Error('install')},v=>{imported=v});
 const picker=$('oneCPicker');picker.querySelector('article input').click();
 assert(picker.querySelector('[data-install]').disabled,'web guard');
 await picker.querySelector('.primary').onclick();assert(imported[0].name==='Демо','import');
 send({action:'complete'})
}
