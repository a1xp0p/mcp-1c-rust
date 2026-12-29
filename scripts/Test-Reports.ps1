#Requires -Version 7.2
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$JUnit,
    [string]$Sarif,
    [datetime]$Since,
    [switch]$FailOnSkipped
)
$ErrorActionPreference='Stop'
foreach ($file in @($JUnit,$Sarif)) {
    if ($file -and $Since -and (Get-Item -LiteralPath $file).LastWriteTimeUtc -lt $Since.ToUniversalTime()) {
        throw "Устаревший отчёт $file"
    }
}
$doc=[xml]::new()
$doc.XmlResolver=$null
$reader=[Xml.XmlReader]::Create((Resolve-Path -LiteralPath $JUnit).Path,[Xml.XmlReaderSettings]@{DtdProcessing='Prohibit';MaxCharactersInDocument=33554432})
try {$doc.Load($reader)} finally {$reader.Dispose()}
if ($doc.DocumentElement.LocalName -cnotin 'testsuite','testsuites') {throw 'Ожидался отчёт JUnit'}
$cases=$doc.SelectNodes("//*[local-name()='testcase']")
$failed=$cases.Where({$_.SelectSingleNode("./*[local-name()='failure' or local-name()='error']")}).Count
$skipped=$cases.Where({$_.SelectSingleNode("./*[local-name()='skipped']")}).Count
$suiteErrors=$doc.SelectNodes("//*[local-name()='testsuite' or local-name()='testsuites'][number(@errors)>0 or number(@failures)>0]").Count
$errors=0
if ($Sarif) {
    $data=Get-Content -LiteralPath $Sarif -Raw | ConvertFrom-Json -AsHashtable
    if ($data.runs -isnot [array] -or !$data.runs.Count) {throw 'Нет запусков SARIF'}
    foreach ($run in $data.runs) {
        if ($run.results -isnot [array]) {throw 'Нет результатов SARIF'}
        foreach ($item in $run.results) {if ($item.level -eq 'error') {$errors++}}
        foreach ($invocation in $run.invocations) {if ($invocation.executionSuccessful -eq $false) {throw 'Сбой анализатора'}}
    }
}
[pscustomobject]@{Tests=$cases.Count;Failed=$failed;Skipped=$skipped;SarifErrors=$errors;FailedSuites=$suiteErrors}
if ($failed -or $suiteErrors -or $errors -or $cases.Count -le $skipped -or ($FailOnSkipped -and $skipped)) {
    throw 'Проверка отчётов не пройдена'
}
