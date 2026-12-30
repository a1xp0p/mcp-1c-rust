#Requires -Version 7.2
[CmdletBinding()]
param([string]$OutputDirectory = 'target/dist',[string]$ExtensionFile)
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Ошибка cargo metadata' }
    $version = $metadata.packages[0].version
    $name = "mcp-1c-rust-$version-windows-x64"
    if (!$IsWindows -or [Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'X64') { throw 'Для этого комплекта нужна Windows x64' }
    $dir = Join-Path $OutputDirectory $name
    if ((Test-Path -LiteralPath $dir) -or (Test-Path -LiteralPath "$dir.zip")) { throw 'Выберите новый OutputDirectory' }
    if ($ExtensionFile -and (Get-FileHash -LiteralPath $ExtensionFile).Hash -ne (Get-Content extension/SHA256.txt -Raw).Trim()) {throw 'Неверный SHA-256 CFE'}
    cargo build --locked --release --all-features
    if ($LASTEXITCODE) { throw 'Ошибка сборки' }
    $exe = Join-Path $metadata.target_directory 'release/mcp-1c-rust.exe'
    if ((& $exe --version) -ne "mcp-1c-rust $version") { throw 'Версия не совпала' }
    New-Item -ItemType Directory -Path "$dir/scripts" | Out-Null
    Copy-Item -LiteralPath $exe,'LICENSE','THIRD_PARTY_NOTICES.md','README.md','TOOLS.md','CHANGELOG.md','PLAN.md','STATUS.md','V2.md','BENCH.md','benchmarks','docs','skills' -Recurse -Destination $dir
    Copy-Item -LiteralPath 'AGENTS.md','CLAUDE.md','SKILLS.md' -Destination $dir
    Copy-Item -LiteralPath 'scripts/Bench-Dump.ps1','scripts/Compare-Setup.ps1','scripts/compare_mcp.py','scripts/compare_sections.py','scripts/Test-WebClient.ps1','scripts/New-PrintForm.ps1' -Destination "$dir/scripts"
    Copy-Item -LiteralPath 'scripts/Test-Configuration.ps1','scripts/Protect-Execution.ps1','scripts/ExecutionGuard.bsl' -Destination "$dir/scripts"
    Copy-Item -LiteralPath 'scripts/Install-Skills.ps1','scripts/Invoke-Analysis.ps1','scripts/Invoke-YAxUnit.ps1','scripts/Test-Reports.ps1','scripts/Install-1CXmlTools.ps1' -Destination "$dir/scripts"
    New-Item -ItemType Directory -Path "$dir/tests" | Out-Null
    Copy-Item -LiteralPath 'tests/skills.ps1','tests/connections.ps1' -Destination "$dir/tests"
    & ./scripts/Install-Skills.ps1 -Client Markdown -Destination $dir
    if ($ExtensionFile) {Copy-Item -LiteralPath $ExtensionFile -Destination "$dir/MCP_HTTPService.cfe"}
    $base = (Resolve-Path -LiteralPath $dir).Path
    Get-ChildItem -LiteralPath $dir -File -Recurse | Sort-Object FullName | ForEach-Object {
        "$((Get-FileHash -LiteralPath $_.FullName).Hash)  $([IO.Path]::GetRelativePath($base,$_.FullName))"
    } | Set-Content -LiteralPath "$OutputDirectory/$name.sha256"
    Move-Item -LiteralPath "$OutputDirectory/$name.sha256" -Destination "$dir/SHA256SUMS.txt"
    Compress-Archive -LiteralPath $dir -DestinationPath "$dir.zip"
    Get-FileHash -LiteralPath "$dir.zip"
} finally { Pop-Location }
