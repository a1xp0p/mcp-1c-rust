#Requires -Version 7.2
param([Parameter(Mandatory)][string]$Exe,[Parameter(Mandatory)][string]$Bases,[switch]$Index)
$ErrorActionPreference='Stop'
$start=[Diagnostics.ProcessStartInfo]::new((Resolve-Path -LiteralPath $Exe).Path)
$start.UseShellExecute=$false
$start.CreateNoWindow=$true
$start.RedirectStandardInput=$start.RedirectStandardOutput=$true
$start.StandardInputEncoding=$start.StandardOutputEncoding=[Text.UTF8Encoding]::new($false)
foreach ($arg in '--stdio','--no-mcp-env','--bases',(Resolve-Path -LiteralPath $Bases).Path){$start.ArgumentList.Add($arg)}
$proc=[Diagnostics.Process]::Start($start)
$script:seq=0
function Invoke-CheckRequest($method,$params) {
    $script:seq++
    $proc.StandardInput.WriteLine((@{jsonrpc='2.0';id=$script:seq;method=$method;params=$params}|ConvertTo-Json -Compress -Depth 10))
    $proc.StandardInput.Flush()
    $line=$proc.StandardOutput.ReadLineAsync().WaitAsync([TimeSpan]::FromMinutes(12)).GetAwaiter().GetResult()
    if (!$line){throw "Нет ответа $method"}
    $reply=$line | ConvertFrom-Json -AsHashtable
    if ($reply.id -ne $script:seq -or $reply.error -or $reply.result.isError){throw "Ошибка $method $($params.name) $($params.arguments.base) $($reply.result.content[0].text)"}
    $reply.result
}
function Invoke-CheckTool($name,$argsMap) {
    $result=Invoke-CheckRequest 'tools/call' @{name=$name;arguments=$argsMap}
    $result.content[0].text | ConvertFrom-Json -AsHashtable
}
try {
    $init=Invoke-CheckRequest initialize @{protocolVersion='2025-11-25'}
    "$($init.serverInfo.name) $($init.serverInfo.version)"
    $catalog=(Invoke-CheckRequest tools/list @{}).tools
    if ($catalog.name | Where-Object {$_ -in 'execute_bsl','job_cancel','job_run','create_record','update_record','delete_record'}) {throw 'Доступ к записи'}
    foreach ($row in (Get-Content $Bases -Raw | ConvertFrom-Json)){
        $base=$row.name
        $service=Invoke-CheckTool service_info @{base=$base}
        $live=Invoke-CheckTool environment_passport @{base=$base}
        $query=Invoke-CheckTool execute_query @{base=$base;query='ВЫБРАТЬ 1 КАК Проверка';limit=1}
        if ($service.access -ne 'read_only' -or !$live.http -or !$live.dump -or !$live.configuration -or $query.total -ne 1 -or ($query.rows|ConvertTo-Json -Compress -Depth 8) -notmatch '\b1\b'){throw "Проверка $base"}
        "$base HTTP $($service.version) read_only OK, query keys $($query.Keys -join ',')"
        if ($Index) {
            $status=Invoke-CheckTool index_status @{base=$base;limit=1}
            if ($status.objects -lt 1 -or $status.errors.total -gt 0){throw "Проверьте XML $base"}
            "$base XML $($status | ConvertTo-Json -Compress -Depth 1 -WarningAction SilentlyContinue | ForEach-Object {$_.Substring(0,[Math]::Min(250,$_.Length))})"
        }
    }
} finally {
    $proc.StandardInput.Close()
    if (!$proc.WaitForExit(5000)) {$proc.Kill()}
    $proc.Dispose()
}
