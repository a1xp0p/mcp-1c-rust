"""Сравнение трёх локальных MCP на иерархической выгрузке БП. Python 3.12+."""
import json, os, re, subprocess, sys, time, threading, queue, statistics, csv
from pathlib import Path
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'target/rivals'
BP = Path(os.environ.get('BENCH_BP', ROOT.parent / 'BUH')).resolve()
MODULE = 'CommonModules/ОбщегоНазначения/Ext/Module.bsl'
REG = OUT/'reg'
HOLDOUT = '--holdout' in sys.argv
DATA = OUT/'holdout' if HOLDOUT else OUT
DATA.mkdir(exist_ok=True,parents=True)
COMMANDS = {
    'baseline': [OUT/'before-metadata.exe','--stdio','--no-mcp-env','--dump',BP,'--index-dir',ROOT/'target/bp-cache'],
    'before': [OUT/'before-managers.exe','--stdio','--no-mcp-env','--dump',BP,'--index-dir',ROOT/'target/bp-cache'],
    'rust': [ROOT/'target/release/mcp-1c-rust.exe','--stdio','--no-mcp-env','--dump',BP,'--index-dir',ROOT/'target/bp-cache'],
    'go': [OUT/'mcp-1c-windows-amd64.exe','--stdio','--no-mcp-env','--dump',BP,'--cache-dir',OUT/'fe','--quiet'],
    'reg': [OUT/'bsl-indexer.exe','serve','--path',REG],
}

class MCP:
    def __init__(self, server):
        self.server = 'rust' if server in ('before','baseline') else server
        env = {k:v for k,v in os.environ.items() if not k.startswith(('MCP_', 'CODE_INDEX_'))}
        env.update(CODE_INDEX_HOME=str(OUT/'home-reg'), MCP_1C_NO_TTY='1')
        self.log = (OUT/(server+'.log')).open('ab')
        self.p = subprocess.Popen(COMMANDS[server],cwd=OUT,env=env,stdin=subprocess.PIPE,
            stdout=subprocess.PIPE, stderr=self.log,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
        self.q = queue.Queue()
        def read():
            try:
                for line in self.p.stdout:
                    self.q.put(json.loads(line))
            finally:
                self.q.put(None)
        threading.Thread(target=read,daemon=True).start()
        self.id = 0

    def rpc(self,method,params,notify=False):
        self.id += 1
        msg = dict(jsonrpc='2.0',method=method,params=params)
        if not notify:
            msg['id'] = self.id
        self.p.stdin.write((json.dumps(msg,ensure_ascii=False)+'\n').encode())
        self.p.stdin.flush()
        if notify:
            return
        while True:
            row = self.q.get(timeout=600)
            if row is None:
                raise RuntimeError('EOF '+self.server)
            if row.get('id') == self.id:
                if 'error' in row:
                    raise ValueError(row['error'])
                return row['result']

    def start(self):
        hello = self.rpc('initialize',dict(protocolVersion='2025-03-26',capabilities={},clientInfo=dict(name='bp-check',version='1')))
        self.rpc('notifications/initialized',{},True)
        self.tools = {v['name']:v['inputSchema'] for v in self.rpc('tools/list',{})['tools']}
        (OUT/(self.server+'-schema.json')).write_text(json.dumps(self.tools,ensure_ascii=False),encoding='utf8')
        print(self.server,hello['serverInfo'],len(self.tools),flush=True)

    def call(self,tool,**args):
        if tool not in self.tools:
            raise ValueError('tool unavailable '+tool)
        self.calls += 1
        res = self.rpc('tools/call',dict(name=tool,arguments=args))
        text = '\n'.join(c.get('text','') for c in res['content'])
        if res.get('isError'):
            raise ValueError(text[:300])
        return text

    def close(self):
        self.p.stdin.close()
        try:
            self.p.wait(timeout=5)
        except subprocess.TimeoutExpired:
            self.p.kill()
            self.p.wait()
        self.log.close()


OBJECTS=['Catalog.Организации','Catalog.Номенклатура','Catalog.Контрагенты',
         'Document.РеализацияТоваровУслуг','Document.ПоступлениеТоваровУслуг','Document.СчетНаОплатуПокупателю']
ENUMS=['АмортизационныеГруппы','АлгоритмыПериодаАмортизации','БазыРаспределенияКосвенныхРасходов']
METHODS=['СообщитьПользователю','ЗначениеРеквизитаОбъекта','ЗначенияРеквизитовОбъекта','ПробаСтендаНеСуществует73489']
TEXTS=['Возврат','СообщитьПользователю','Новый Запрос','ПробаСтендаНеСуществует73489']
if HOLDOUT:
    OBJECTS=['Catalog.Склады','Catalog.ФизическиеЛица','Document.СписаниеСРасчетногоСчета','Document.ПоступлениеНаРасчетныйСчет']
    ENUMS, METHODS, TEXTS = [], [], []

def xml(path):
    tree=ET.parse(path)
    for n in tree.iter():
        n.tag=n.tag.split('}')[-1]
    return tree.getroot()[0]

def truth():
    # Separate XML reader. Follow references from each subscription, guarding cycles.
    data={}
    def sources(n,tag):
        return [v.text.strip().split(':')[-1] for v in n.findall('Properties/'+tag+'//*')
                if v.tag in ('Type','TypeSet') and v.text and v.text.strip()]
    types={f.stem:sources(xml(f),'Type') for f in (BP/'DefinedTypes').glob('*.xml')}
    subs={f.stem:sources(xml(f),'Source') for f in (BP/'EventSubscriptions').glob('*.xml')}
    for obj in OBJECTS:
        kind,name=obj.split('.')
        target={kind+s+t for s in ('Object','Ref','Manager','') for t in ('','.'+name)}
        def applies(src,seen):
            if src in target:
                return True
            if not src.startswith('DefinedType.') or src in seen:
                return False
            return any(applies(t,seen|{src}) for t in types[src.split('.')[1]])
        data['subscriptions '+obj]=sorted(k for k,ss in subs.items() if any(applies(v,set()) for v in ss))
        n=xml(BP/(kind+'s')/(name+'.xml'))
        for test,tag in [('attributes','Attribute'),('tables','TabularSection')]:
            data[test+' '+obj]=sorted(e.findtext('Properties/Name') for e in n.findall('ChildObjects/'+tag))
    for name in ENUMS:
        n=xml(BP/'Enums'/(name+'.xml'))
        data['values Enum.'+name]=sorted(e.findtext('Properties/Name') for e in n.findall('ChildObjects/EnumValue'))
    for term in TEXTS:
        data['text '+term]=[MODULE+':'+str(i) for i,l in enumerate((BP/MODULE).read_text(encoding='utf-8-sig').split('\n'),1) if term.casefold() in l.casefold()]
    for term in METHODS:
        data['definition '+term]=[]
    if METHODS:
        pattern=r'^\s*(?:Асинх\s+|Async\s+)?(?:Процедура|Функция|Function|Procedure)\s+('+'|'.join(METHODS)+r')\s*\('
        found=subprocess.check_output(['rg','--no-ignore','--hidden','--no-heading','-in','-g','*.bsl',pattern,'.'],cwd=BP).decode()
        for hit in found.splitlines():
            p,i,l=hit.split(':',2)
            word=re.search(pattern,l,re.I)[1]
            term=next(t for t in METHODS if word.casefold()==t.casefold())
            data['definition '+term].append(p.replace('\\','/').removeprefix('./')+':'+i)
    for k,v in data.items():
        print(k,len(v))
    (DATA/'truth.json').write_text(json.dumps(data,ensure_ascii=False),encoding='utf8')

def reg(m,tool,**kw):
    d=json.loads(m.call(tool,**kw))
    if 'result' not in d:
        raise ValueError(str(d)[:180])
    return d['result']

def get_rows(m,task,term):
    s=m.server
    if task=='definition' and s=='rust':
        d=json.loads(m.call('go_to_definition',query=term,limit=500))
        if d['read_errors'] or d['total']!=len(d['rows']):
            raise ValueError('incomplete')
        return [x['path']+':'+str(x['line']) for x in d['rows']]
    if task=='definition' and s=='reg':
        d=reg(m,'find_symbol',name=term,limit=500)
        return [x['file_path'].removeprefix('base/')+':'+str(x['line_start']) for x in d['functions'] if x['name'].casefold()==term.casefold()]
    if task in ('text','definition'):
        args=dict(mode='exact',query=term,path=MODULE) if task=='text' else dict(mode='regex',query=r'(?i)^\s*(?:Асинх\s+|Async\s+)?(?:Процедура|Функция|Function|Procedure)\s+'+re.escape(term)+r'\s*\(')
        rows=[]
        offset=0
        for _ in range(50):
            if s=='reg':
                d=reg(m,'grep_code',pattern=term,path_glob='base/'+MODULE,limit=50,offset=offset)
                for f,lines in (d['files'] or {}).items():
                    rows.extend(f.removeprefix('base/')+':'+x.split(':',1)[0].strip() for x in lines if re.match(r'\s*\d+:',x))
                nxt=len(rows) if d.get('truncated') or d.get('has_more') or d.get('complete') is False else None
            else:
                t=m.call('search_code',**args,limit=50,offset=offset)
                if s=='rust':
                    d=json.loads(t)
                    rows.extend(x['path']+':'+str(x['line']) for x in d['rows'])
                    nxt=d['next_offset']
                else:
                    hits=re.findall(r'(?m)^### .*?\(строка (\d+)\)\s*\nФайл в выгрузке \x60([^\x60]+)\x60',t)
                    if not hits and not re.search(r'(?i)не найден|совпадениями: 0|нет совпадений|ничего не|совпадений нет',t):
                        raise ValueError(t[:160])
                    rows.extend(f+':'+n for n,f in hits)
                    page=re.search(r'offset=(\d+)',t)
                    nxt=int(page[1]) if page else None
            if nxt is None:
                return rows
            if nxt<=offset:
                raise ValueError('stalled page')
            offset=nxt
        raise ValueError('too many pages')
    kind,name=term.split('.')
    if s=='reg':
        rows=[]
        for _ in range(30):
            if task=='subscriptions':
                d=reg(m,'get_event_subscriptions',source=term,limit=2000,offset=len(rows))
                block=d
                key=task
            else:
                key=dict(attributes='attributes',tables='tabular_sections',values='enum_values')[task]
                d=reg(m,'get_object_structure',full_name=term,sections=[key],offset=len(rows))
                block=d.get('attributes') or {}
            rows.extend(x['name'] if isinstance(x,dict) else x for x in block[key])
            if not (d.get(key+'_has_more') or block.get(key+'_truncated')):
                return rows
        raise ValueError('too many pages')
    args=dict(object_type=kind,name=name)
    if s=='rust' and task!='subscriptions':
        args.update(section='tabularParts' if task=='tables' else task,limit=1000)
    t=m.call('find_event_subscriptions',**args) if task=='subscriptions' else m.call('metadata_summary',kind='object',**args)
    if s=='go':
        fence=chr(96)*3
        d=json.loads(t.split(fence+'json',1)[1].split(fence,1)[0])
        values=d['table_parts' if task=='tables' else task]
    else:
        d=json.loads(t)
        values=d if task=='subscriptions' else d['tabularParts' if task=='tables' else task]
    return [x['name'] for x in values]

def run(server,rounds):
    tasks=json.loads((DATA/'truth.json').read_text(encoding='utf8'))
    m=MCP(server)
    try:
        start=time.perf_counter()
        m.start()
        m.calls=0
        for _ in range(50):
            try:
                if not get_rows(m,'text','Функция ЗначениеРеквизитаОбъекта('):
                    raise ValueError('empty warmup')
                break
            except ValueError as ex:
                if 'индекс' not in str(ex) or server!='go':
                    raise
                time.sleep(2)
        else:
            raise TimeoutError('warmup')
        print('ready',round(time.perf_counter()-start,2),flush=True)
        with (DATA/(server+'-results.jsonl')).open('w',encoding='utf8') as file:
            for i in range(rounds):
                for key in list(tasks)[::1 if i%2==0 else -1]:
                    task,term=key.split(' ',1)
                    m.calls=0
                    start=time.perf_counter()
                    error=None
                    try:
                        rows=get_rows(m,task,term)
                    except (ValueError,TypeError,KeyError,IndexError) as e:
                        error=str(e)[:250]
                        rows=[]
                    elapsed=round(1000*(time.perf_counter()-start),3)
                    expected=set(tasks[key])
                    actual=set(rows)
                    ok=error is None and expected==actual and len(rows)==len(actual)
                    item=dict(task=key,round=i+1,ms=elapsed,calls=m.calls,ok=ok,expected=len(expected),actual=len(rows),missing=sorted(expected-actual),extra=sorted(actual-expected),error=error)
                    print(json.dumps(item,ensure_ascii=False),file=file,flush=True)
                    print(i,key,elapsed,len(rows),len(expected),error or ('ok' if ok else 'FAIL'),flush=True)
    finally:
        m.close()


def report(servers):
    results={}
    for s in servers:
        lines=(DATA/(s+'-results.jsonl')).read_text(encoding='utf8').splitlines()
        results[s]=[json.loads(line) for line in lines]
    tasks=list(json.loads((DATA/'truth.json').read_text(encoding='utf8')))
    groups=list(dict.fromkeys(t.split()[0] for t in tasks))
    with (DATA/'results.csv').open('w',encoding='utf-8-sig',newline='') as f:
        csvout=csv.writer(f)
        csvout.writerow(['server','task','expected','received','correct_all','calls','median_ms','runs_ms','missing','extra','error'])
        for s,rows in results.items():
            rounds=max(x['round'] for x in rows)
            for i in range(1,rounds+1):
                if sorted(x['task'] for x in rows if x['round']==i)!=sorted(tasks):
                    raise ValueError(f'Incomplete round {s} {i}')
            timings={}
            good=set()
            for task in tasks:
                series=[x for x in rows if x['task']==task]
                times=[x['ms'] for x in series]
                timings[task]=statistics.median(times)
                if all(x['ok'] for x in series):
                    good.add(task)
                item=next((x for x in series if not x['ok']),series[0])
                csvout.writerow([s,task,item['expected'],item['actual'],task in good,item['calls'],timings[task],
                                 ' / '.join(map(str,times)),' | '.join(item['missing']),' | '.join(item['extra']),item['error']])
            print(s,len(good),'/',len(tasks),'rounds',rounds,'sum_ms',round(sum(timings.values()),1))
            for group in groups:
                subset=[t for t in tasks if t.startswith(group+' ')]
                comparable=[timings[t] for t in subset if t in good]
                print(group,len(comparable),len(subset),statistics.median(comparable) if comparable else '-',
                      'all',round(sum(timings[t] for t in subset),1))

if __name__=='__main__':
    if sys.argv[1]=='report':
        report([s for s in sys.argv[2:] if s!='--holdout'])
    elif sys.argv[1]=='truth':
        truth()
    else:
        run(sys.argv[1],int(sys.argv[2]))
