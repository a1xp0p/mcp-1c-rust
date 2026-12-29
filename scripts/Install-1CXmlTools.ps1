#Requires -Version 7.2
# Отдельный пакет PowerShell. Ничего из архива при установке не выполняется.
[CmdletBinding(SupportsShouldProcess)]
param([Parameter(Mandatory)][string]$Destination, [string]$Archive)
$ErrorActionPreference='Stop'
$commit='081855f072c3d297df4cd2a894abf316997f1a01'
$sha='8D136A4889FD089133C1C15AD1D3BC366CF1E2460066FEFDB185196B5A201732'
$root = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destination)
if (Test-Path -LiteralPath $root) { throw 'Укажите новый каталог для пакета' }
if (!$PSCmdlet.ShouldProcess($root,"Установить PowerShell из cc-1c-skills $commit")) {return}
$temp=$null
try {
    if (!$Archive) {
        $temp=[IO.Path]::GetTempFileName()
        Invoke-WebRequest "https://codeload.github.com/Nikolay-Shirokov/cc-1c-skills/zip/$commit" -OutFile $temp
        $Archive=$temp
    }
    $stream=[IO.File]::OpenRead((Resolve-Path -LiteralPath $Archive).Path)
    if ((Get-FileHash -InputStream $stream -Algorithm SHA256).Hash -ne $sha) {throw 'Неверный SHA-256 архива cc-1c-skills'}
    $stream.Position=0
    $zip=[IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Read)
    New-Item -Path $root -ItemType Directory | Out-Null
    foreach ($entry in $zip.Entries) {
        if (!$entry.FullName.StartsWith("cc-1c-skills-$commit/")) {continue}
        $path=$entry.FullName.Substring("cc-1c-skills-$commit/".Length)
        if ($path -notmatch '^(LICENSE|docs/.+\.md|\.claude/skills/(?!web-test/|img-grid/)[a-z0-9-]+/.+\.(ps1|md|json|xml|bsl))$') {continue}
        $file=[IO.Path]::GetFullPath($path,$root)
        if ([IO.Path]::GetRelativePath($root,$file).StartsWith('..')) {throw 'Путь вне каталога пакета'}
        [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($file)) | Out-Null
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$file)
    }
    [pscustomobject]@{Commit=$commit;Skills=Join-Path $root '.claude/skills';License=Join-Path $root 'LICENSE'}
} finally {
    if ($zip) {$zip.Dispose()}
    if ($stream) {$stream.Dispose()}
    if ($temp) {Remove-Item -LiteralPath $temp}
}
