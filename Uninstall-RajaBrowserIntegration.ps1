$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$protocolKey = "HKCU:\Software\Classes\raja"
if (Test-Path -LiteralPath $protocolKey) {
    $uiExecutable = Join-Path $PSScriptRoot "raja-ui.exe"
    $commandKey = Join-Path $protocolKey "shell\open\command"
    $registeredCommand = if (Test-Path -LiteralPath $commandKey) {
        (Get-Item -LiteralPath $commandKey).GetValue("")
    }
    if ($registeredCommand -and $registeredCommand -like "*$uiExecutable*") {
        Remove-Item -LiteralPath $protocolKey -Recurse -Force
        Write-Output "Raja browser link handling was removed for the current Windows user."
    } else {
        Write-Output "The raja: protocol now belongs to another application; it was left unchanged."
    }
} else {
    Write-Output "Raja browser link handling is not registered."
}

$manifestPath = Join-Path $PSScriptRoot "com.raja.browser.json"
foreach ($browserReg in @(
    "HKCU:\Software\Google\Chrome\NativeMessagingHosts\com.raja.browser",
    "HKCU:\Software\Microsoft\Edge\NativeMessagingHosts\com.raja.browser",
    "HKCU:\Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\com.raja.browser"
)) {
    if (Test-Path -LiteralPath $browserReg) {
        $existing = (Get-Item -LiteralPath $browserReg).GetValue("")
        if ($existing -and $existing -eq $manifestPath) {
            Remove-Item -LiteralPath $browserReg -Recurse -Force
        }
    }
}
if (Test-Path -LiteralPath $manifestPath -PathType Leaf) {
    Remove-Item -LiteralPath $manifestPath -Force
}
