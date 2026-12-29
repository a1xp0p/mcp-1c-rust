#Requires -Version 7.2
[CmdletBinding(SupportsShouldProcess)]
param([string]$Destination = (Join-Path $HOME '.codex/skills'))
$ErrorActionPreference='Stop'
$source = Join-Path $PSScriptRoot '../skills'
foreach ($name in @('mcp-1c-analysis','mcp-1c-query','mcp-1c-review')) {
    $target = Join-Path $Destination $name
    if (Test-Path -LiteralPath $target) { Write-Warning "Уже существует $target"; continue }
    if ($PSCmdlet.ShouldProcess($target,'Установить навык')) {
        New-Item -ItemType Directory -Path $target | Out-Null
        Copy-Item -LiteralPath (Join-Path $source "$name/SKILL.md") -Destination $target
    }
}
