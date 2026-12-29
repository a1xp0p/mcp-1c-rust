#Requires -Version 7.2
# Only for the disposable Demo fixture. Run in a clean pwsh with MCP_1C_PASSWORD_LAB.
param([Parameter(Mandatory)][string]$Exe,[Parameter(Mandatory)][switch]$IsolatedDemo)
$ErrorActionPreference='Stop'
if (!$IsolatedDemo -or !$env:MCP_1C_PASSWORD_LAB) {throw 'Нужна отдельная Demo с McpLab'}
if (Get-ChildItem Env:MCP_1C_* | Where-Object Name -ne MCP_1C_PASSWORD_LAB) {throw 'Очистите прочие MCP_1C_*'}
$url='http://127.0.0.1:49183/demo28/hs/mcp-1c'
$config=New-TemporaryFile
function Invoke-DemoTool($name,$arguments=@{},$expectedError='') {
    $arguments.base='lab'
    $rpc=@{jsonrpc='2.0';id=1;method='tools/call';params=@{name=$name;arguments=$arguments}}
    $reply=$rpc | ConvertTo-Json -Compress -Depth 8 | & $Exe --stdio --bases $config.FullName | ConvertFrom-Json
    if ($LASTEXITCODE -or !$reply.result.content) {throw "RPC $name"}
    $body=$reply.result.content[0].text
    if ($expectedError -and $reply.result.isError -and $body.Contains($expectedError)) {return}
    if ($expectedError -or $reply.result.isError) {throw "$name $body"}
    $body | ConvertFrom-Json
}
function Wait-DemoState($id,$state) {
    for ($i=0;$i -lt 25;$i++) {
        $row=(Invoke-DemoTool get_background_job @{job_id=$id}).rows[0]
        if ($row.id -eq $id -and $row.state -like $state) {return}
        Start-Sleep -Milliseconds 200
    }
    throw "Состояние задания $id — $($row.state)"
}
try {
    @{name='lab';base=$url;user='McpLab';password_env='MCP_1C_PASSWORD_LAB';access='execute'} |
        ConvertTo-Json -AsArray | Set-Content -LiteralPath $config.FullName
    $demo=(Invoke-DemoTool execute_bsl @{mode='eval';code='Метаданные.Имя';confirm=$true}).result
    if ($demo -ne 'Demo') {throw 'Только Demo'}
    $jobs=(Invoke-DemoTool list_scheduled_jobs).rows
    if ($jobs.Count -ne 1 -or $jobs[0].name -ne 'LabTest' -or !$jobs[0].enabled) {throw 'Нужен LabTest'}
    $s=$jobs[0].id
    Invoke-DemoTool execute_bsl @{mode='eval';code='1';confirm=$false} 'confirm=true'
    Invoke-DemoTool job_run @{job_id=$s;confirm=$false} 'confirm=true'
    Invoke-DemoTool get_background_job @{job_id=(New-Guid).ToString()} 'не найдено'
    $short=(Invoke-DemoTool job_run @{job_id=$s;confirm=$true}).result
    Wait-DemoState $short 'Задание выполнено'
    Invoke-DemoTool job_cancel @{job_id=$short;confirm=$true} 'Задание выполнено'
    $code='Сообщить(Строка(ФоновыеЗадания.Выполнить("РегламентныеЗаданияСлужебный.Долгое", Новый Массив, "'+$s+'").УникальныйИдентификатор));'
    $long=(Invoke-DemoTool execute_bsl @{mode='full';code=$code;confirm=$true}).result
    Wait-DemoState $long 'Задание выполняется'
    Invoke-DemoTool job_cancel @{job_id=$long;confirm=$false} 'confirm=true'
    if ((Invoke-DemoTool job_cancel @{job_id=$long;confirm=$true}).result -ne 'cancel_requested') {throw 'Отмена'}
    Wait-DemoState $long '*отменено*'
    $rows=(Invoke-DemoTool job_history @{job_id=$s}).rows
    if ($long -in $rows.id -or @($rows | Where-Object id -eq $short).Count -ne 1) {throw 'История запусков'}
    Start-Sleep -Seconds 1
    $last=(Invoke-DemoTool job_run @{job_id=$s;confirm=$true}).result
    Wait-DemoState $last 'Задание выполнено'
    $one=(Invoke-DemoTool job_history @{job_id=$s;limit=1}).rows
    if ($one.Count -ne 1 -or $one[0].id -ne $last) {throw 'Порядок истории'}
    "OK Demo job_run, job_history, get_background_job, job_cancel, execute_bsl ($short, $long, $last)"
} finally {
    Remove-Item -LiteralPath $config.FullName
}
