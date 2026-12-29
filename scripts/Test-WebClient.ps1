#Requires -Version 7.2
# Проверка отображения тестовой публикации через локальный W3C WebDriver.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][uri]$Url,
    [Parameter(Mandatory)][ValidateNotNullOrEmpty()][string]$ExpectedText,
    [uri]$Driver='http://127.0.0.1:9515',
    [ValidateSet('chrome','MicrosoftEdge')][string]$Browser='chrome',
    [string]$Selector='body',
    [ValidateRange(1,180)][int]$TimeoutSeconds=30
)
$ErrorActionPreference='Stop'
if (!$Url.IsAbsoluteUri -or $Url.Scheme -notin 'http','https' -or $Url.UserInfo) {throw 'Укажите URL тестовой публикации без учётных данных'}
if (!$Driver.IsLoopback -or $Driver.Scheme -notin 'http','https') {throw 'Нужен локальный WebDriver'}
function Invoke-DriverRequest([string]$Method,[string]$Path,$Payload) {
    $request=@{Method=$Method;Uri=($Driver.AbsoluteUri.TrimEnd('/')+$Path);TimeoutSec=$TimeoutSeconds;MaximumRedirection=0}
    if ($null -ne $Payload) {
        $request.ContentType='application/json; charset=utf-8'
        $request.Body=($Payload | ConvertTo-Json -Compress -Depth 10)
    }
    (Invoke-RestMethod @request).value
}
$options=if ($Browser -eq 'chrome') {'goog:chromeOptions'} else {'ms:edgeOptions'}
$caps=@{browserName=$Browser; $options=@{args=@('--headless=new')};timeouts=@{pageLoad=$TimeoutSeconds*1000}}
$session=(Invoke-DriverRequest POST '/session' @{capabilities=@{alwaysMatch=$caps}}).sessionId
if (!$session) {throw 'Не создан сеанс WebDriver'}
$path='/session/'+[uri]::EscapeDataString($session)
try {
    Invoke-DriverRequest POST "$path/url" @{url=$Url.AbsoluteUri} | Out-Null
    $watch=[Diagnostics.Stopwatch]::StartNew()
    do {
        $elements=Invoke-DriverRequest POST "$path/elements" @{using='css selector';value=$Selector}
        foreach ($element in $elements) {
            $id=[uri]::EscapeDataString($element.'element-6066-11e4-a52e-4f735466cecf')
            $text=Invoke-DriverRequest GET "$path/element/$id/text"
            if ($text -and $text.Contains($ExpectedText)) {
                return [pscustomobject]@{Passed=$true;Browser=$Browser;WaitMs=$watch.ElapsedMilliseconds}
            }
        }
        Start-Sleep -Milliseconds 250
    } while ($watch.Elapsed.TotalSeconds -lt $TimeoutSeconds)
    throw 'В веб-клиенте не найден ожидаемый текст'
} finally {
    Invoke-DriverRequest DELETE $path | Out-Null
}
