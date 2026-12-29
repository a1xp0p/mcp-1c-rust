#Requires -Version 7.2
[CmdletBinding(SupportsShouldProcess)]
param([Parameter(Mandatory)][string]$Module,[Parameter(Mandatory)][string]$Output,
      [Parameter(Mandatory)][ValidatePattern('^[\p{L}_][\p{L}0-9_]{0,79}$')][string]$Role)
$ErrorActionPreference='Stop'
$text=Get-Content -Raw -LiteralPath $Module -Encoding utf8
$execute=[regex]'(?im)^[ \t]*Функция\s+ВыполнениеPOST\(Запрос\)[ \t]*\r?$'
$version=[regex]'(?ims)(^Функция\s+ВерсияGET\(Запрос\).*?)(^[ \t]*Возврат ОтветJSON\(Результат\);)'
if ($execute.Matches($text).Count -ne 1 -or $version.Matches($text).Count -ne 1 -or $text.Contains('execute_protocol')) {throw 'Нужны исходные обработчики ВыполнениеPOST и ВерсияGET с ОтветJSON(Результат)'}
$guard=(Get-Content -Raw -LiteralPath "$PSScriptRoot/ExecutionGuard.bsl").Replace('@ROLE@',$Role)
$add='    Результат.Вставить("execute_protocol", "mcp-1c-rust/execute-1");'+"`n"+'    Результат.Вставить("can_execute", MCPИсполнениеРазрешено());'
$text=$version.Replace($text,{param($m) $m.Groups[1].Value+$add+"`n"+$m.Groups[2].Value})
$text=$execute.Replace($text,{param($m) $guard})
if ($PSCmdlet.ShouldProcess($Output,'Сформировать новый модуль для тестовой сборки')) {
    $stream=[IO.File]::Open($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Output),[IO.FileMode]::CreateNew)
    try {
        $writer=[IO.StreamWriter]::new($stream,[Text.UTF8Encoding]::new($true))
        $writer.Write($text)
        $writer.Dispose()
    } finally {$stream.Dispose()}
}
