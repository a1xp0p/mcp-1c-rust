#Requires -Version 7.2
param([string]$Archive, [string]$Exe)
$ErrorActionPreference='Stop'
$root=Join-Path $PSScriptRoot '..'
$out=Join-Path $root "target/test-skills-$([guid]::NewGuid())"
$install=Join-Path $root 'scripts/Install-Skills.ps1'
$check=Join-Path $root 'scripts/Test-Reports.ps1'
foreach ($client in 'Codex','Claude','Agents','Markdown') {
    $dir=Join-Path $out $client
    & $install -Client $client -Destination $dir
    if ($client -eq 'Markdown') {
        if ((Select-String -Path "$dir/mcp-1c.md" -Pattern '^## mcp-1c').Count -ne 16) {throw $client}
    } else {
        if ((Get-ChildItem "$dir/*/SKILL.md").Count -ne 16) {throw $client}
        'local' | Set-Content "$dir/mcp-1c/SKILL.md"
        & $install -Client $client -Destination $dir -WarningAction SilentlyContinue
        if ((Get-Content "$dir/mcp-1c/SKILL.md") -ne 'local') {throw 'Затёрт навык'}
    }
}
$report="$out/test.xml"
'<testsuite><testcase name="ok"/></testsuite>' | Set-Content $report
'{"runs":[{"results":[]}]}' | Set-Content "$out/test.sarif"
if ((& $check $report -Sarif "$out/test.sarif").Tests -ne 1) {throw 'JUnit'}
foreach ($body in '', '<testcase><skipped/></testcase>', '<testcase><error/></testcase>') {
    "<testsuite>$body</testsuite>" | Set-Content $report
    $failed=$false
    try { & $check $report | Out-Null } catch { $failed=$true }
    if (!$failed) {throw 'Пропущена ошибка JUnit'}
}
& {
    $seen=[Collections.Generic.List[string]]::new()
    function Invoke-RestMethod {
        param($Uri,$Method,$TimeoutSec,$MaximumRedirection,$ContentType,$Body)
        $seen.Add("$Method $Uri")
        switch -Regex ($Uri) {
            '/session$' {return @{value=@{sessionId='demo'}}}
            '/elements$' {return @{value=@(@{'element-6066-11e4-a52e-4f735466cecf'='example'})}}
            '/example/text$' {return @{value='Тест приложения'}}
            default {return @{value=$null}}
        }
    }
    $web=& "$root/scripts/Test-WebClient.ps1" -Url 'http://localhost/demo' -ExpectedText 'Тест'
    if (!$web.Passed -or $seen[-1] -notlike 'DELETE */session/demo') {throw 'WebDriver'}
}
'OK Install-Skills, Test-Reports, WebDriver mock'
if (!$Archive) {return}
if (!$Exe) {throw 'Для интеграционного теста укажите -Exe'}
$tools=(& "$root/scripts/Install-1CXmlTools.ps1" -Archive $Archive -Destination "$out/pack").Skills
function Invoke-XmlExample([string]$Name,[string[]]$Params) {
    $lines=& pwsh -NoProfile -File "$tools/$Name/scripts/$Name.ps1" @Params
    if ($LASTEXITCODE -ne 0) {throw "$Name $lines"}
    $lines | Select-String 'WARN|Validation OK|Result:' | ForEach-Object Line
}
'{"type":"Catalog","name":"Тест"}' | Set-Content "$out/meta.json"
'{"name":"Читатель","objects":["Catalog.Тест: @view"]}' | Set-Content "$out/role.json"
'{"dataSets":[{"name":"Тест","query":"ВЫБРАТЬ 1 КАК Число","fields":["Число"]}]}' | Set-Content "$out/skd.json"
'{"title":"Тест","attributes":[{"name":"Текст","type":"string"}],"elements":[{"input":"Текст"}]}' | Set-Content "$out/form.json"
$cf="$out/main"
Invoke-XmlExample cf-init @('-Name','Demo','-OutputDir',$cf)
foreach ($kind in 'meta','role') {
    Invoke-XmlExample "$kind-compile" @('-JsonPath',"$out/$kind.json",'-OutputDir',$cf)
}
Invoke-XmlExample form-compile @('-JsonPath',"$out/form.json",'-OutputPath',"$out/Form.xml")
Invoke-XmlExample skd-compile @('-DefinitionFile',"$out/skd.json",'-OutputPath',"$out/Template.xml")
Invoke-XmlExample cfe-init @('-Name','DemoExt','-OutputDir',"$out/ext",'-ConfigPath',$cf)
Invoke-XmlExample cfe-validate @('-ExtensionPath',"$out/ext",'-ConfigPath',$cf)
$files=@{role="$cf/Roles/Читатель/Ext/Rights.xml";form="$out/Form.xml";skd="$out/Template.xml";cfe="$out/ext/Configuration.xml";meta="$cf/Catalogs/Тест.xml"}
foreach ($kind in $files.Keys) {
    if ($kind -ne 'cfe') {Invoke-XmlExample "$kind-validate" @($files[$kind])}
    $params=@{name='xml_validate';arguments=@{content=(Get-Content -LiteralPath $files[$kind] -Raw);kind=$kind}}
    $reply=@{jsonrpc='2.0';id=$kind;method='tools/call';params=$params} | ConvertTo-Json -Compress -Depth 9 | & $Exe --stdio --no-mcp-env | ConvertFrom-Json
    if ($reply.result.isError -or !($reply.result.content[0].text | ConvertFrom-Json).valid) {throw "xml_validate $kind"}
}
'OK XML PowerShell + Rust'
