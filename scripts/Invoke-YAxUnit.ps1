#Requires -Version 7.2
[CmdletBinding(SupportsShouldProcess)]
param(
    [Parameter(Mandatory)][string]$Platform,
    [Parameter(Mandatory)][string]$TestBase,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [ValidateRange(1,1440)][int]$TimeoutMinutes=30,
    [switch]$CheckReport,
    [switch]$FailOnSkipped
)
$ErrorActionPreference = 'Stop'
$exe = (Get-Item -LiteralPath $Platform).FullName
if ([IO.Path]::GetFileName($exe) -notin '1cv8.exe','1cv8c.exe') { throw 'Нужен клиент 1С' }
$base = (Get-Item -LiteralPath $TestBase).FullName
if (!(Test-Path -LiteralPath (Join-Path $base '1Cv8.1CD') -PathType Leaf)) { throw 'Нужна файловая тестовая база с YAxUnit' }
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Выберите новый каталог отчёта' }
if ($OutputDirectory.Contains(';')) { throw 'Используйте каталог без точки с запятой' }
if (!$PSCmdlet.ShouldProcess($base, 'Выполнить тесты YAxUnit с возможным изменением данных')) { return }
$dir = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$report = Join-Path $dir 'junit.xml'
$exitFile = Join-Path $dir 'exit.txt'
$config = Join-Path $dir 'run.json'
@{ reportPath=$report; reportFormat='jUnit'; exitCode=$exitFile } | ConvertTo-Json | Set-Content -LiteralPath $config -Encoding utf8
$info = [Diagnostics.ProcessStartInfo]::new($exe)
$info.UseShellExecute = $false
$info.WindowStyle = 'Hidden'
foreach ($arg in @('ENTERPRISE','/F',$base,'/DisableStartupDialogs','/DisableStartupMessages','/C',"RunUnitTests=$config")) { $info.ArgumentList.Add($arg) }
$process = [Diagnostics.Process]::Start($info)
if (!$process.WaitForExit($TimeoutMinutes * 60000)) { throw "Превышено время ожидания. Сеанс $($process.Id) оставлен открытым. Проверьте состояние базы перед повтором." }
if (!(Test-Path -LiteralPath $report -PathType Leaf)) { throw 'Нет отчёта JUnit' }
$report
if ($process.ExitCode -ne 0 -or (Get-Content -Raw -LiteralPath $exitFile).Trim() -ne '0') { throw 'Проверьте ошибки в отчёте YAxUnit' }
if ($CheckReport -or $FailOnSkipped) {
    & "$PSScriptRoot/Test-Reports.ps1" -JUnit $report -FailOnSkipped:$FailOnSkipped
}
