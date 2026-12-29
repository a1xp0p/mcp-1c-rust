#Requires -Version 7.2
# Использовать только собственные сценарии и отдельные тестовые каталоги.
# В итог не попадают URL, аргументы, данные базы или тексты ошибок платформы.
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Cases,
    [Parameter(Mandatory)][string[]]$ServerArgs
)
$ErrorActionPreference = 'Stop'
$scenarios = Get-Content -LiteralPath $Cases -Raw -Encoding utf8 | ConvertFrom-Json -AsHashtable
$start = [Diagnostics.ProcessStartInfo]::new((Resolve-Path -LiteralPath $Exe).Path)
$start.UseShellExecute = $false
$start.RedirectStandardInput = $true
$start.RedirectStandardOutput = $true
$start.StandardInputEncoding = $start.StandardOutputEncoding = [Text.UTF8Encoding]::new($false)
foreach ($arg in (@('--no-mcp-env','--stdio') + $ServerArgs)) { $start.ArgumentList.Add($arg) }
$server = [Diagnostics.Process]::Start($start)
$script:seq = 0
function Invoke-TestRpc($method, $parameters) {
    $script:seq++
    $request = @{jsonrpc='2.0';id=$script:seq;method=$method;params=$parameters}
    $server.StandardInput.WriteLine(($request | ConvertTo-Json -Compress -Depth 50))
    $server.StandardInput.Flush()
    $line = $server.StandardOutput.ReadLineAsync().WaitAsync([TimeSpan]::FromMinutes(3)).GetAwaiter().GetResult()
    if (!$line) {throw 'Сервер закрыл поток'}
    $response = $line | ConvertFrom-Json -AsHashtable -Depth 100
    if ($response.id -ne $script:seq) {throw 'Нарушена последовательность ответов'}
    return $response
}
try {
    $tools = (Invoke-TestRpc 'tools/list' @{}).result.tools
    $prompts = (Invoke-TestRpc 'prompts/list' @{}).result.prompts
    if (!$tools -or !$prompts) {throw 'Нет каталога MCP'}
    $failed = 0
    $results = @{}
    # Порядок задаётся файлом сценариев. Например, удаление требует id созданной заметки.
    $names = @($scenarios.Keys) + @($tools.name | Where-Object { !$scenarios.Contains($_) })
    foreach ($name in $names) {
        $ok = $false
        if ($name -cin $tools.name -and $scenarios.Contains($name)) {
            $params = $scenarios[$name]
            foreach ($key in @($params.Keys)) {
                if ($params[$key] -is [string] -and $params[$key] -match '^@from:(\w+)\.(\w+)$') {
                    $previous = $results[$Matches[1]]
                    if (!$previous -or !$previous[$Matches[2]]) {throw "Нет результата для $name"}
                    $params[$key] = $previous[$Matches[2]]
                }
            }
            $reply = Invoke-TestRpc 'tools/call' @{name=$name;arguments=$params}
            $ok = !$reply.error -and !$reply.result.isError -and !!$reply.result.content
            if ($ok -and $name -in 'external_read','memory_add') {
                $results[$name] = $reply.result.content[0].text | ConvertFrom-Json -AsHashtable
            }
        }
        if (!$ok) {$failed++}
        [pscustomobject]@{Scenario="tool/$name";Passed=$ok}
    }
    foreach ($prompt in $prompts) {
        $values = @{}
        foreach ($arg in $prompt.arguments) {$values[$arg.name]='Пример'}
        $reply = Invoke-TestRpc 'prompts/get' @{name=$prompt.name;arguments=$values}
        $ok = !$reply.error -and !!$reply.result.messages
        if (!$ok) {$failed++}
        [pscustomobject]@{Scenario="prompt/$($prompt.name)";Passed=$ok}
    }
    if ($failed) {throw "Не пройдено сценариев: $failed"}
} finally {
    $server.StandardInput.Close()
    if (!$server.WaitForExit(5000)) { $server.Kill() }
    $server.Dispose()
}
