#Requires -Version 7.2
[CmdletBinding(SupportsShouldProcess)]
param(
    [string]$Destination,
    [ValidateSet('Codex','Claude','Agents','Markdown')][string]$Client='Codex'
)
$ErrorActionPreference='Stop'
$source = Join-Path $PSScriptRoot '../skills'
if (!$Destination) {
    $Destination = switch ($Client) {
        Codex { Join-Path $(if ($env:CODEX_HOME) {$env:CODEX_HOME} else {Join-Path $HOME '.codex'}) 'skills' }
        Claude { Join-Path $HOME '.claude/skills' }
        Agents { Join-Path $PWD '.agents/skills' }
        Markdown { $PWD.Path }
    }
}
$skills = Get-ChildItem -LiteralPath $source -Directory -Filter 'mcp-1c*' | Sort-Object Name
if ($Client -eq 'Markdown') {
    $target = Join-Path $Destination 'mcp-1c.md'
    if (Test-Path -LiteralPath $target) { Write-Warning "Уже существует $target"; return }
    $sections = foreach ($skill in $skills) {
        $text = Get-Content -LiteralPath (Join-Path $skill.FullName 'SKILL.md') -Raw
        $body = ($text -split '(?m)^---\r?$',3)[2].Trim()
        "## $($skill.Name)`n`n$body"
    }
    if ($PSCmdlet.ShouldProcess($target,'Собрать инструкции для ИИ')) {
        [IO.Directory]::CreateDirectory($Destination) | Out-Null
        New-Item -ItemType File -Path $target -Value ("# mcp-1c-rust`n`n"+($sections -join "`n`n")) | Out-Null
    }
    return
}
foreach ($skill in $skills) {
    $target = Join-Path $Destination $skill.Name
    if (Test-Path -LiteralPath $target) { Write-Warning "Уже существует $target"; continue }
    if ($PSCmdlet.ShouldProcess($target,'Установить навык')) {
        New-Item -ItemType Directory -Path $target | Out-Null
        Copy-Item -LiteralPath (Join-Path $skill.FullName 'SKILL.md') -Destination $target
    }
}
