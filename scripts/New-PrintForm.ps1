#Requires -Version 7.2
[CmdletBinding(SupportsShouldProcess)]
param([Parameter(Mandatory)][string]$Exe,[Parameter(Mandatory)][string]$Tools,
      [Parameter(Mandatory)][string]$Name,[Parameter(Mandatory)][string[]]$Fields,
      [Parameter(Mandatory)][string]$Output)
$ErrorActionPreference='Stop'
if (Test-Path -LiteralPath $Output) {throw 'Нужен новый каталог'}
if (!$PSCmdlet.ShouldProcess($Output,'Собрать макет и модуль печати')) {return}
$req=@{jsonrpc='2.0';id=1;method='tools/call';params=@{name='generate_print_form';arguments=@{name=$Name;fields=$Fields}}}
$reply=$req | ConvertTo-Json -Compress -Depth 8 | & $Exe --stdio --no-mcp-env | ConvertFrom-Json
if ($LASTEXITCODE -or $reply.error -or $reply.result.isError){throw 'Проверьте имя макета и поля'}
$code=($reply.result.content[0].text | ConvertFrom-Json).code
if (!$code){throw 'Нет кода печати'}
$dir=(New-Item -ItemType Directory -Path $Output).FullName
$cells=for($i=0;$i -lt $Fields.Count;$i++) {@{col=$i+1;param=$Fields[$i]}}
@{columns=$Fields.Count;areas=@(
    @{name='Шапка';rows=@(@{cells=$Fields})}
    @{name='Строка';rows=@(@{cells=@($cells)})}
)} | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath "$dir/print.json"
$code | Set-Content -LiteralPath "$dir/Print.bsl" -Encoding utf8BOM
& pwsh -NoProfile -File "$Tools/mxl-compile/scripts/mxl-compile.ps1" -JsonPath "$dir/print.json" -OutputPath "$dir/Template.xml"
if ($LASTEXITCODE) {throw 'Ошибка сборки макета'}
& pwsh -NoProfile -File "$Tools/mxl-validate/scripts/mxl-validate.ps1" -TemplatePath "$dir/Template.xml"
if ($LASTEXITCODE) {throw 'Ошибка проверки макета'}
