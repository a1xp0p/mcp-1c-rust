#Requires -Version 7.2
param([Parameter(Mandatory)][ValidateSet('prepare','serve','stop')]$Action)
$ErrorActionPreference='Stop'
$root=(Resolve-Path "$PSScriptRoot/..").Path
$dir=Join-Path $root 'target/rivals'
$env:CODE_INDEX_HOME="$dir/home-reg"
if($Action -eq 'stop'){
    & "$dir/bsl-indexer.exe" daemon stop
    exit $LASTEXITCODE
}
if($Action -eq 'serve'){
    & "$dir/bsl-indexer.exe" daemon run
    exit $LASTEXITCODE
}
$bp=if($env:BENCH_BP){(Resolve-Path $env:BENCH_BP).Path}else{(Resolve-Path "$root/../BUH").Path}
if(!(Test-Path "$bp/Configuration.xml")){throw 'Нет Configuration.xml'}
if(Test-Path "$dir/reg/base"){throw 'Для новой копии БП нужен свободный путь target/rivals/reg/base'}
New-Item -ItemType Directory -Force $env:CODE_INDEX_HOME,"$dir/reg" | Out-Null
function Get-BenchRelease($url,$file,$hash){
    if(!(Test-Path -LiteralPath $file)){
        Invoke-WebRequest $url -OutFile $file
    }
    if((Get-FileHash -LiteralPath $file).Hash -ne $hash){throw "SHA256 $file"}
}
Get-BenchRelease 'https://github.com/feenlace/mcp-1c/releases/download/v1.30.1/mcp-1c-windows-amd64.exe' "$dir/mcp-1c-windows-amd64.exe" '9bebefdda5da910cabdb173cd15436b5cea91513c34b67b21b50b7be971d6c0a'
Get-BenchRelease 'https://github.com/Regsorm/code-index-mcp/releases/download/v1.30.0/bsl-indexer-windows-x64.zip' "$dir/bsl-indexer-windows-x64.zip" '1b02f1424798ed78b252ab1ecfd3abee238304b00b0d2cdd4c52d38468acad50'
Expand-Archive "$dir/bsl-indexer-windows-x64.zip" $dir -Force
robocopy $bp "$dir/reg/base" *.xml *.bsl /E /XJ /MT:8 /R:1 /W:1 /NFL /NDL /NP "/LOG:$dir/copy.log"
if($LASTEXITCODE -ge 8){throw "Ошибка копирования БП"}
@"
[daemon]
http_port = 0
max_concurrent_initial = 1

[[paths]]
path = "$($dir.Replace('\','/'))/reg"
alias = "default"
language = "bsl"
"@ | Set-Content "$env:CODE_INDEX_HOME/daemon.toml" -Encoding utf8
& "$dir/mcp-1c-windows-amd64.exe" --stdio --no-mcp-env --dump $bp --cache-dir "$dir/fe" --build-index
if($LASTEXITCODE){throw 'Ошибка индекса feenlace'}
& "$dir/bsl-indexer.exe" index "$dir/reg" --force
if($LASTEXITCODE){throw 'Ошибка индекса Regsorm'}
