#Requires -Version 7.2
param([Parameter(Mandatory)]$Exe,[Parameter(Mandatory)]$Dump,[string]$IndexDir,[switch]$OlympExample,[switch]$Graph,[switch]$GraphFirst)
$ErrorActionPreference='Stop'
$root=(Resolve-Path $Dump).Path
if($OlympExample){
    $questions=Get-Content (Join-Path $root 'questions.json') -Raw | ConvertFrom-Json
    $root=Join-Path $root 'dump/base'
} else {
    $module='CommonModules/ОбщегоНазначения/Ext/Module.bsl'
    $source=Join-Path $root $module
    $expectedLines=@((Select-String -LiteralPath $source -SimpleMatch 'Возврат').LineNumber)
    if($expectedLines.Count -le 50){throw 'Нужна выгрузка БП с модулем ОбщегоНазначения и более 50 строк с Возврат'}
    # Эталон по XML. Раскрываем только типы, достижимые из Source.
    function Test-BenchSource($node,$seen) {
        foreach($item in $node.SelectNodes(".//*[local-name()='Type' or local-name()='TypeSet']")){
            $type=$item.InnerText.Trim() -replace '^.*:',''
            if($type -match '^Catalog(Object|Ref|Manager)?(\.Организации)?$'){return $true}
            if($type -match '^DefinedType\.([\p{L}\d_]+)$' -and $seen.Add($type)){
                $file=Join-Path $root "DefinedTypes/$($Matches[1]).xml"
                $xml=[xml](Get-Content -LiteralPath $file -Raw)
                if(Test-BenchSource $xml.MetaDataObject.DefinedType.Properties.Type $seen){return $true}
            }
        }
        return $false
    }
    $expectedSubs=@(foreach($file in Get-ChildItem "$root/EventSubscriptions/*.xml"){
        $xml=[xml](Get-Content -LiteralPath $file.FullName -Raw)
        $props=$xml.MetaDataObject.EventSubscription.Properties
        if(Test-BenchSource $props.Source ([Collections.Generic.HashSet[string]]::new())){$props.Name}
    })
    if(!$expectedSubs.Count){throw 'Нет эталонных подписок для Организации'}
}
$proc=[Diagnostics.Process]::new()
$p=$proc.StartInfo
$p.FileName=(Resolve-Path $Exe).Path
$p.UseShellExecute=$false
$p.CreateNoWindow=$true
$p.RedirectStandardInput=$p.RedirectStandardOutput=$true
$p.StandardInputEncoding=$p.StandardOutputEncoding=[Text.UTF8Encoding]::new($false)
foreach($arg in @('--stdio','--no-mcp-env','--dump',$root)){$p.ArgumentList.Add($arg)}
if($IndexDir){$p.ArgumentList.Add('--index-dir');$p.ArgumentList.Add([IO.Path]::GetFullPath($IndexDir))}
function Invoke-BenchRpc($method,$params){
    $proc.StandardInput.WriteLine((@{jsonrpc='2.0';id=1;method=$method;params=$params}|ConvertTo-Json -Compress -Depth 8))
    $reply=$proc.StandardOutput.ReadLineAsync().WaitAsync([TimeSpan]::FromMinutes(15)).GetAwaiter().GetResult()|ConvertFrom-Json
    if(!$reply.result -or $reply.result.isError){throw ($reply|ConvertTo-Json -Depth 6)}
    $reply.result
}
function Invoke-BenchTool($name,$arguments){
    $timer=[Diagnostics.Stopwatch]::StartNew()
    $response=Invoke-BenchRpc 'tools/call' @{name=$name;arguments=$arguments}
    $v=$response.content[0].text|ConvertFrom-Json -NoEnumerate
    Write-Host "$name $($timer.Elapsed.TotalMilliseconds.ToString("F2")) ms"
    return ,$v
}
function Test-BenchGraph {
    $query='ОбщегоНазначения.ЗначениеРеквизитаОбъекта'
    foreach($attempt in 1,2){
        $calls=Invoke-BenchTool method_calls @{query=$query;path=$module}
        if($calls.total -ne 1 -or $calls.rows[0].declaration.path -ne $module -or $calls.unreadable.Count){throw 'Ошибка графа'}
        $proc.Refresh()
        Write-Host "Graph $attempt working set $([math]::Round($proc.WorkingSet64 / 1MB)) MiB, incoming $($calls.rows[0].incoming.Count), outgoing $($calls.rows[0].outgoing.Count)"
        $body=$calls | ConvertTo-Json -Depth 16 -Compress
        $digest=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($body)))
        if($attempt -eq 1){$first=$digest;Write-Host "Graph SHA256 $digest"}elseif($first -ne $digest){throw 'Ответ графа изменился'}
    }
}
try {
    $timer=[Diagnostics.Stopwatch]::StartNew()
    $null=$proc.Start()
    $null=Invoke-BenchRpc initialize @{protocolVersion='2025-03-26';capabilities=@{};clientInfo=@{name='bench';version='1'}}
    Write-Host "initialize $($timer.Elapsed.TotalMilliseconds.ToString("F2")) ms"
    $proc.StandardInput.WriteLine('{"jsonrpc":"2.0","method":"notifications/initialized"}')
    if($GraphFirst){Test-BenchGraph}
    $status=Invoke-BenchTool index_status @{}
    $proc.Refresh()
    Write-Host "$($status.modules) modules, $($status.errors.total) errors, working set $([math]::Round($proc.WorkingSet64 / 1MB)) MiB"
    if($status.persistent){
        Write-Host "SQLite $($status.sqlite_bytes) bytes, XML reused $($status.reused)/$($status.parsed_files), BSL reused $($status.reused_modules)/$($status.modules), by stamp XML $($status.unchanged_xml), BSL $($status.unchanged_modules)"
    }
    if($OlympExample){
        if($status.errors.total){throw 'Ошибки индекса'}
        foreach($op in 'O5.1','O9.1'){
            $case=$questions | Where-Object op -EQ $op
            if(!$case){throw "Нет вопроса $op"}
            if($op -eq 'O5.1'){
                $result=Invoke-BenchTool go_to_definition @{query=$case.vars.name}
                if($result.read_errors -or $result.total -ne $result.rows.Count){throw 'Неполный список объявлений'}
                $answer=@($result.rows.path)
            } else {
                $kind,$id=$case.vars.object -split '\.',2
                $result=Invoke-BenchTool find_event_subscriptions @{object_type=$kind;name=$id}
                $answer=@($result.name)
            }
            if(Compare-Object $case.truth $answer){throw "Расхождение $op"}
            "PASS $op"
        }
        return
    }
    $sub=Invoke-BenchTool find_event_subscriptions @{name='Организации';object_type='Catalog'}
    Write-Host "$($sub.Count) subscriptions"

    if($status.errors.total){$status.errors.rows | Select-Object -First 5 | Write-Warning}
    if(Compare-Object $expectedSubs @($sub.name)){throw 'Расхождение подписок'}
    $lines=[Collections.Generic.List[int]]::new()
    $searchTime=[Diagnostics.Stopwatch]::StartNew()
    do {
        $hits=Invoke-BenchTool search_code @{mode='exact';query='Возврат';path=$module;offset=$lines.Count;limit=50}
        if($null -eq $hits.has_more -or $hits.offset -ne $lines.Count){throw 'Нет корректной пагинации'}
        foreach($row in $hits.rows){
            if($row.path -ne $module){throw 'Чужой модуль'}
            $lines.Add($row.line)
        }
        if($hits.has_more -and (!$hits.rows.Count -or $hits.next_offset -ne $lines.Count -or $lines.Count -ge $expectedLines.Count)){throw 'Неверное продолжение'}
    } while($hits.has_more)
    Write-Host "All pages $($searchTime.ElapsedMilliseconds) ms, $($lines.Count) lines"
    if(($expectedLines -join ',') -ne ($lines -join ',')){throw 'Расхождение строк'}
    foreach($q in 'СообщитьПользователю','ЗначениеРеквизитаОбъекта','СообщитьПользователю'){
        $line=@((Select-String -LiteralPath $source -Pattern "^\s*(Процедура|Функция)\s+$q\s*\(").LineNumber)
        $defs=Invoke-BenchTool go_to_definition @{query=$q;limit=500}
        $found=@($defs.rows | Where-Object path -EQ $module)
        if($defs.read_errors -or $line.Count -ne 1 -or $found.Count -ne 1 -or $found[0].line -ne $line[0]){throw "Ошибка объявления $q"}
    }
    $proc.Refresh()
    Write-Host "Working set after definitions $([math]::Round($proc.WorkingSet64 / 1MB)) MiB"
    if($Graph -and !$GraphFirst){
        $before=Invoke-BenchTool index_status @{}
        if($before.graph_loaded -eq $true){throw 'Граф загружен до запроса вызовов'}
        Test-BenchGraph
    }
    if($Graph -or $GraphFirst){
        $after=Invoke-BenchTool index_status @{}
        if($after.graph_loaded -eq $false){throw 'Граф не загружен после запроса вызовов'}
    }
    if($status.errors.total){throw 'Ошибки индекса'}
    'PASS'
} finally {
    if($proc.Id -and !$proc.HasExited){$proc.StandardInput.Close();if(!$proc.WaitForExit(3000)){$proc.Kill()}}
}
