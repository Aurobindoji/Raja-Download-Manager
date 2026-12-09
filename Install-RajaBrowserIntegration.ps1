[CmdletBinding()]
param(
    [switch]$Force,
    [string]$ExtensionId = "ibngbpcefenejfcmjnkiegolfalbcdlk"
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$uiExecutable = Join-Path $PSScriptRoot "raja-ui.exe"
if (-not (Test-Path -LiteralPath $uiExecutable -PathType Leaf)) {
    throw "raja-ui.exe must be in the same folder as this installer script."
}

$protocolKey = "HKCU:\Software\Classes\raja"
$commandKey = Join-Path $protocolKey "shell\open\command"
if (Test-Path -LiteralPath $commandKey) {
    $existingCommand = (Get-Item -LiteralPath $commandKey).GetValue("")
    if ($existingCommand -and $existingCommand -notlike "*$uiExecutable*" -and -not $Force) {
        throw "The raja: protocol is already registered to another application: $existingCommand"
    }
}
New-Item -Path $commandKey -Force | Out-Null
Set-Item -Path $protocolKey -Value "URL:Raja download link"
New-ItemProperty -Path $protocolKey -Name "URL Protocol" -PropertyType String -Value "" -Force |
    Out-Null
$command = '"' + $uiExecutable + '" "%1"'
Set-Item -Path $commandKey -Value $command

$hostExecutable = Join-Path $PSScriptRoot "raja-browser-host.exe"
if (Test-Path -LiteralPath $hostExecutable -PathType Leaf) {
    $manifestPath = Join-Path $PSScriptRoot "com.raja.browser.json"
    $allowedOrigins = @("chrome-extension://$ExtensionId/")
    if ($ExtensionId -ne "fgloankgfdmmebbalhnnloijbeihdbgc") {
        $allowedOrigins += "chrome-extension://fgloankgfdmmebbalhnnloijbeihdbgc/"
    }
    $manifest = @{
        name = "com.raja.browser"
        description = "RAJA browser download bridge"
        path = $hostExecutable
        type = "stdio"
        allowed_origins = $allowedOrigins
    } | ConvertTo-Json -Compress
    [System.IO.File]::WriteAllText($manifestPath, $manifest, [System.Text.UTF8Encoding]::new($false))

    foreach ($browserReg in @(
        "HKCU:\Software\Google\Chrome\NativeMessagingHosts\com.raja.browser",
        "HKCU:\Software\Microsoft\Edge\NativeMessagingHosts\com.raja.browser",
        "HKCU:\Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\com.raja.browser"
    )) {
        New-Item -Path $browserReg -Force | Out-Null
        Set-Item -Path $browserReg -Value $manifestPath
    }
    Write-Output "Raja native messaging bridge registered for Chrome, Edge, and Brave."
}

Write-Output "Raja browser link handling is registered for the current Windows user."
Write-Output "Load the browser-extension folder as an unpacked Chrome, Edge, or Brave extension."
