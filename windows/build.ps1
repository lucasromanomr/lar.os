param([switch]$Smoke, [switch]$Layout)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$fx = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
$csc = "$fx\csc.exe"
$common = @('/nologo','/optimize+','/platform:anycpu','/warnaserror+','/resource:images.txt,images.txt','/resource:start.sh,start.sh')
$ui = @("/lib:$fx\WPF",'/r:WindowsBase.dll,PresentationCore.dll,PresentationFramework.dll,System.Xaml.dll,System.Web.Extensions.dll,System.Drawing.dll,System.Windows.Forms.dll',
        '/resource:..\web\src\i18n\windows.json,windows.json','/resource:Launcher.xaml,Launcher.xaml',
        '/resource:..\web\public\icon-192.png,logo.png','/win32icon:LarOS.ico')
# ICO container with the same PNG as the installed web app.
$png = [IO.File]::ReadAllBytes((Resolve-Path '..\web\public\icon-192.png'))
$header = [byte[]](0,0,1,0,1,0,192,192,0,0,1,0,32,0)
[IO.File]::WriteAllBytes("$PSScriptRoot\LarOS.ico", [byte[]]($header + [BitConverter]::GetBytes([int]$png.Length) + [BitConverter]::GetBytes(22) + $png))
& $csc @common @ui /target:winexe /out:LarOS.exe Host.cs GuestImage.cs Launcher.cs
if ($LASTEXITCODE) { throw 'Launcher compiler failed' }
if ($Layout) {
    & $csc @common @ui /main:LarOS.Layout /out:layout.exe Host.cs GuestImage.cs Launcher.cs .\tests\Layout.cs
    if ($LASTEXITCODE) { throw 'Layout compiler failed' }
    .\layout.exe
    if ($LASTEXITCODE) { throw 'Layout test failed' }
}
if ($Smoke) {
    & $csc @common /r:System.Web.Extensions.dll /out:smoke.exe Host.cs GuestImage.cs .\tests\Smoke.cs
    if ($LASTEXITCODE) { throw 'Compiler failed' }
    .\smoke.exe
    if ($LASTEXITCODE) { throw 'Test failed' }
}
