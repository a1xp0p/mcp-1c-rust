#Requires -Version 7.2
[CmdletBinding(SupportsShouldProcess)]
param([Parameter(Mandatory)][string]$Platform,[Parameter(Mandatory)][string]$Source,
      [Parameter(Mandatory)][string]$Output,[ValidateRange(1,120)][int]$TimeoutMinutes=15,
      [string]$Extension)
$ErrorActionPreference='Stop'
$exe=(Resolve-Path -LiteralPath $Platform).Path
$src=(Resolve-Path -LiteralPath $Source).Path
if ([IO.Path]::GetFileName($exe) -ine '1cv8.exe' -or !(Test-Path -LiteralPath "$src/Configuration.xml")) {throw 'Нужны 1cv8.exe и полная выгрузка Configuration.xml'}
$root=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Output)
if ((Test-Path -LiteralPath $root) -or !$root.Contains(':') -or $root.Contains(';') -or $root.StartsWith($src+'\',[StringComparison]::OrdinalIgnoreCase)) {throw 'Укажите новый отдельный каталог'}
if (!$PSCmdlet.ShouldProcess($root,'Проверить выгрузку в новой одноразовой базе')) {return}
New-Item -ItemType Directory -Path $root | Out-Null
$db=Join-Path $root db
$dump=Join-Path $root export
New-Item -ItemType Directory -Path $dump | Out-Null
function Invoke-DesignerStep([string]$Stage,[string[]]$Options) {
    $log=Join-Path $root "$Stage.log"
    $info=[Diagnostics.ProcessStartInfo]::new($exe)
    $info.UseShellExecute=$false
    $info.WindowStyle='Hidden'
    $info.CreateNoWindow=$true
    if ($Stage -eq 'create') {
        $info.Arguments='CREATEINFOBASE File="'+$db+'" /DisableStartupDialogs /Out "'+$log+'"'
    } else {
        foreach ($arg in (@('DESIGNER','/F',$db,'/DisableStartupDialogs','/DisableStartupMessages','/Out',$log)+$Options)) {$info.ArgumentList.Add($arg)}
    }
    $process=[Diagnostics.Process]::Start($info)
    if (!$process.WaitForExit($TimeoutMinutes*60000)){throw "Таймаут $Stage. Процесс $($process.Id) работает в отдельной базе"}
    if ($process.ExitCode -ne 0){throw "Ошибка $Stage ($($process.ExitCode)), см. $log"}
}
Invoke-DesignerStep create @()
if (!(Test-Path -LiteralPath "$db/1Cv8.1CD")){throw 'Не создана тестовая база'}
Invoke-DesignerStep load @('/LoadConfigFromFiles',$src)
if ($Extension) {
    $ext=(Resolve-Path -LiteralPath $Extension).Path
    $extName=([xml](Get-Content -Raw -LiteralPath "$ext/Configuration.xml")).MetaDataObject.Configuration.Properties.Name
    if ($extName -notmatch '^[\p{L}_][\p{L}0-9_]*$') {throw 'Неверное имя расширения'}
    Invoke-DesignerStep update @('/UpdateDBCfg')
    Invoke-DesignerStep extension @('/LoadConfigFromFiles',$ext,'-Extension',$extName)
    Invoke-DesignerStep checkExtension @('/CheckConfig','-Extension',$extName,'-Server','-CheckModules','-IncorrectReferences')
    Invoke-DesignerStep package @('/DumpCfg',"$root/$extName.cfe",'-Extension',$extName)
    if (!(Test-Path -LiteralPath "$root/$extName.cfe")) {throw 'Нет файла CFE'}
}
Invoke-DesignerStep check @('/CheckConfig','-ClientServer','-ThinClient','-Server','-ExternalConnection','-CheckModules','-IncorrectReferences')
Invoke-DesignerStep export @('/DumpConfigToFiles',$dump)
if (!(Test-Path -LiteralPath "$dump/Configuration.xml")){throw 'Нет контрольной выгрузки'}
$forms=Get-ChildItem $src -Filter 'Form.xml' -Recurse -File
foreach ($form in $forms) {
    $key=[IO.Path]::GetRelativePath($src,$form.FullName)
    if (!(Test-Path -LiteralPath (Join-Path $dump $key))){throw "Нет формы в контрольной выгрузке $key"}
}
[pscustomobject]@{Directory=$root;Forms=@($forms).Count;CheckConfig='Completed';Runtime='NOT_RUN'}
