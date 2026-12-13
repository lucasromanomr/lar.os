param([switch]$Smoke)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$csc = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
$common = @('/nologo','/optimize+','/platform:anycpu','/warnaserror+','/resource:images.txt,images.txt','/resource:start.sh,start.sh')
if ($Smoke) {
    & $csc @common /out:smoke.exe Host.cs GuestImage.cs .\tests\Smoke.cs
    if ($LASTEXITCODE) { throw 'Compiler failed' }
    .\smoke.exe
    if ($LASTEXITCODE) { throw 'Test failed' }
}
