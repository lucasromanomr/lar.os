# Exercise the actual shipping WinExe, including its console-free WSL calls.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$client = Start-Process -FilePath "$PSScriptRoot\..\LarOS.exe" -PassThru
function Wait-Control([string]$Id, [string]$Label) {
    $condition = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::AutomationIdProperty, $Id)
    for ($i = 0; $i -lt 120; $i++) {
        Start-Sleep -Milliseconds 1000
        $client.Refresh()
        if ($client.HasExited) { throw 'Launcher exited early' }
        if ($client.MainWindowHandle -eq 0) { continue }
        $root = [System.Windows.Automation.AutomationElement]::FromHandle($client.MainWindowHandle)
        $element = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
        if ($element -and $element.Current.Name -eq $Label) { return $element }
        if ($element) { Write-Host $element.Current.Name }
    }
    throw "Timed out waiting for $Label"
}
function Invoke-Control([string]$Id, [string]$Label) {
    $element = Wait-Control $Id $Label
    $element.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
}
try {
    Invoke-Control Primary 'Start server'
    $null = Wait-Control Primary 'Open panel'
    if ((Invoke-RestMethod 'http://127.0.0.1:3100/api/health') -ne 'ok') { throw 'Panel unavailable' }
    Invoke-Control Stop 'Stop server'
    $null = Wait-Control Primary 'Start server'
    if (!$client.CloseMainWindow() -or !$client.WaitForExit(10000)) { throw 'Cannot close launcher' }
    Write-Host 'Desktop controls started and stopped the installed server.'
} finally {
    if (!$client.HasExited) { $client.Kill() }
}
