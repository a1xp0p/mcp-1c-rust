#Requires -Version 7.2
[CmdletBinding(SupportsShouldProcess)]
param(
    [Parameter(Mandatory)][string]$Analyzer,
    [Parameter(Mandatory)][string]$Dump,
    [Parameter(Mandatory)][string]$OutputDirectory
)
$ErrorActionPreference = 'Stop'
$exe = (Get-Item -LiteralPath $Analyzer).FullName
$source = (Get-Item -LiteralPath $Dump).FullName
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Выберите новый каталог для отчёта' }
if (!$PSCmdlet.ShouldProcess($source, 'Запустить bsl-analyzer')) { return }
$dir = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
& $exe analyze -s $source -r sarif -o $dir -q
$code = $LASTEXITCODE
$report = Join-Path $dir 'bsl-analyzer.sarif'
if (!(Test-Path -LiteralPath $report -PathType Leaf)) { throw "Нет SARIF, код завершения $code" }
$runs = (Get-Content -Raw -LiteralPath $report | ConvertFrom-Json -Depth 100).runs
if (!$runs) { throw 'Некорректный SARIF' }
[pscustomobject]@{ Report=$report; Findings=@($runs.results | Where-Object { $null -ne $_ }).Count; ExitCode=$code }
if ($code -ne 0) { throw "bsl-analyzer завершился с кодом $code. Проверьте отчёт." }
