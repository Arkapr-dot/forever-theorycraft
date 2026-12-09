# Run the shipped executable through the Windows accessibility API on an isolated CI account.
using namespace System.Windows.Automation
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or !(Test-Path -LiteralPath $env:INSTALLED_APP -PathType Leaf)) {
    throw 'This test requires the installed application on the Windows CI runner.'
}
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes,System.Windows.Forms
$script:app = $null
$rules = @()

function Start-Builder {
    $script:app = Start-Process -FilePath $env:INSTALLED_APP -PassThru
    $until = [DateTime]::UtcNow.AddSeconds(35)
    do {
        $script:app.Refresh()
        if ($script:app.HasExited) { throw "Application exited on startup: $($script:app.ExitCode)" }
        if ($script:app.MainWindowHandle -ne [IntPtr]::Zero) { return }
        Start-Sleep -Milliseconds 150
    } while ([DateTime]::UtcNow -lt $until)
    throw 'The installed application did not create its main window.'
}

function Find-Control([ControlType]$type, [string]$namePattern) {
    $window = [AutomationElement]::FromHandle($script:app.MainWindowHandle)
    $filter = [PropertyCondition]::new([AutomationElement]::ControlTypeProperty, $type)
    foreach ($item in $window.FindAll([TreeScope]::Descendants, $filter)) {
        if ($item.Current.IsEnabled -and $item.Current.Name -match $namePattern) { return $item }
    }
}

function Wait-Control([ControlType]$type, [string]$namePattern) {
    $until = [DateTime]::UtcNow.AddSeconds(20)
    do {
        try {
            $item = Find-Control $type $namePattern
            if ($null -ne $item) { return $item }
        } catch [ElementNotAvailableException] {
            # React may replace a control between enumerating the tree and reading its name.
        }
        Start-Sleep -Milliseconds 150
    } while ([DateTime]::UtcNow -lt $until)
    $window = [AutomationElement]::FromHandle($script:app.MainWindowHandle)
    $names = $window.FindAll([TreeScope]::Descendants, [Condition]::TrueCondition) |
        ForEach-Object { if ($_.Current.Name) { $_.Current.Name } } | Select-Object -Last 100
    throw "Missing $($type.ProgrammaticName) matching $namePattern. Visible to UI Automation: $($names -join ' | ')"
}

# WebView2 can expose a table cell as a data item or a text node.
function Wait-Name([string]$name) {
    $until = [DateTime]::UtcNow.AddSeconds(20)
    $filter = [PropertyCondition]::new([AutomationElement]::NameProperty, $name)
    do {
        $window = [AutomationElement]::FromHandle($script:app.MainWindowHandle)
        if ($window.FindFirst([TreeScope]::Descendants, $filter)) { return }
        Start-Sleep -Milliseconds 150
    } while ([DateTime]::UtcNow -lt $until)
    $names = $window.FindAll([TreeScope]::Descendants, [Condition]::TrueCondition) |
        ForEach-Object { if ($_.Current.Name) { $_.Current.Name } } | Select-Object -Last 100
    throw "Missing accessible content '$name'. Visible to UI Automation: $($names -join ' | ')"
}

function Press-Button([string]$pattern) {
    $button = Wait-Control ([ControlType]::Button) $pattern
    Write-Host "Activating UI control $pattern"
    $invoke = $null
    if ($button.TryGetCurrentPattern([InvokePattern]::Pattern, [ref]$invoke)) {
        $invoke.Invoke()
        return
    }
    # WebView2 can expose an aria-expanded button through ExpandCollapse instead of Invoke.
    $toggle = $null
    if ($button.TryGetCurrentPattern([ExpandCollapsePattern]::Pattern, [ref]$toggle)) {
        if ($toggle.Current.ExpandCollapseState -eq [ExpandCollapseState]::Expanded) {
            $toggle.Collapse()
        } else {
            $toggle.Expand()
        }
        return
    }
    $button.SetFocus()
    [System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
}

function Set-Field([string]$pattern, [string]$value) {
    $field = Wait-Control ([ControlType]::Edit) $pattern
    $field.GetCurrentPattern([ValuePattern]::Pattern).SetValue($value)
}

function Check-Field([string]$pattern, [string]$expected) {
    $field = Wait-Control ([ControlType]::Edit) $pattern
    $actual = $field.GetCurrentPattern([ValuePattern]::Pattern).Current.Value
    if ($actual -cne $expected) { throw "Wrong value for $pattern. Expected '$expected', found '$actual'." }
}

function Wait-Focus([string]$name) {
    $until = [DateTime]::UtcNow.AddSeconds(10)
    do {
        $current = [AutomationElement]::FocusedElement.Current.Name
        if ($current -eq $name) { return }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $until)
    throw "Expected keyboard focus on '$name', found '$current'."
}

function Close-Builder {
    if (!$script:app.CloseMainWindow() -or !$script:app.WaitForExit(15000)) { throw 'Saved window did not close.' }
    if ($script:app.ExitCode -ne 0) { throw "Unexpected application exit: $($script:app.ExitCode)" }
    $script:app = $null
}

try {
    # Block only the tested executables for the duration of this job. UI Automation uses local OS calls.
    $runtimePaths = @(
        "${env:ProgramFiles(x86)}\Microsoft\EdgeWebView\Application\*\msedgewebview2.exe",
        "$env:ProgramFiles\Microsoft\EdgeWebView\Application\*\msedgewebview2.exe",
        "$env:LOCALAPPDATA\Microsoft\EdgeWebView\Application\*\msedgewebview2.exe"
    )
    $runtimes = @(Get-Item $runtimePaths -ErrorAction SilentlyContinue)
    if (!$runtimes.Count) { throw 'A local WebView2 Runtime is required.' }
    $activeNetworks = @(Get-NetConnectionProfile)
    if (!$activeNetworks.Count) { Write-Host 'The runner has no active network connection.' }
    foreach ($network in $activeNetworks) {
        $networkProfileName = if ($network.NetworkCategory -eq 'DomainAuthenticated') { 'Domain' } else { [string]$network.NetworkCategory }
        if ((Get-NetFirewallProfile -Name $networkProfileName -PolicyStore ActiveStore).Enabled -ne 'True') {
            throw "Cannot enforce the offline test on the $networkProfileName network."
        }
    }
    foreach ($program in @($env:INSTALLED_APP) + @($runtimes.FullName)) {
        $rule = New-NetFirewallRule -DisplayName "Forever Theorycraft offline smoke $([guid]::NewGuid())" -Program $program -Direction Outbound -Action Block -Profile Any
        $rules += $rule.Name
    }
    $env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $env:RUNNER_TEMP "ftc-webview-$([guid]::NewGuid())"
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--force-renderer-accessibility --disable-background-networking'

    Start-Builder
    $version = (Get-Content src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
    $null = Wait-Control ([ControlType]::Text) ('^Version ' + [regex]::Escape($version) + '$')
    Press-Button '^Synthetic demo$'
    Press-Button '^Inspect Intellect$'
    Wait-Name 'Intellect trace'
    Wait-Name 'Intellect observed 17.00 points'
    Wait-Name 'Intellect calculated 16 points'
    Wait-Name 'Intellect difference -1 points (discrepancy)'
    Press-Button '^Resources$'
    Press-Button '^Inspect Maximum mana$'
    Wait-Name 'Maximum mana trace'
    Wait-Name 'Maximum mana calculated 76 points'
    Press-Button '^Observed final$'
    Wait-Name 'Intellect observed 17.00 points'
    Press-Button '^Offensive Stats$'
    Wait-Name 'Intellect spell crit contribution calculated 85/2 basis points'
    Press-Button '^Character library$'
    Press-Button '^Game data$'
    Press-Button '^Preview included pack$'
    $null = Wait-Control ([ControlType]::Text) '^Talent validation unavailable$'
    Press-Button '^Activate pack$'
    $null = Wait-Control ([ControlType]::Text) '^Active pack.*1\.60\.1\.71139'
    Press-Button '^Game data$'
    Press-Button '^Create character$'
    Set-Field '^Character name' 'Acceptance sheet'
    Set-Field '^Race$' 'Manual ancestry'
    Set-Field '^Class$' 'Hybrid'
    Set-Field '^Level$' '44'
    Set-Field '^Critical strike value$' '0.00'
    Set-Field '^Intellect value$' '17.00'
    Set-Field '^Game build$' 'observed-test-build'
    Set-Field '^Active buffs$' 'Test observation'
    Press-Button '^Save character$'
    $openOriginal = '^(?:A\s*)?Acceptance sheet(?:\s|$)'
    $null = Wait-Control ([ControlType]::Button) $openOriginal
    Close-Builder

    Start-Builder
    Press-Button $openOriginal
    $null = Wait-Control ([ControlType]::Text) '^Character build differs from active pack 1\.60\.1\.71139'
    Check-Field '^Critical strike value$' '0.00'
    Check-Field '^Critical strike unit$' '%'
    Check-Field '^Maximum mana value$' ''
    Check-Field '^Game build$' 'observed-test-build'
    Check-Field '^Active buffs$' 'Test observation'
    Press-Button '^Calculated stats$'
    Wait-Name 'Intellect observed 17.00 points'
    Press-Button '^Calculated components$'
    Press-Button '^Inspect Intellect$'
    Wait-Name 'Intellect evidence gap'
    Press-Button '^Manual sheet$'
    Check-Field '^Intellect value$' '17.00'
    Set-Field '^Character name' 'Edited acceptance sheet'

    $cancel = Wait-Control ([ControlType]::Button) '^Cancel$'
    $foreground = New-Object -ComObject WScript.Shell
    if (!$foreground.AppActivate($script:app.Id)) { throw 'Installed window could not receive keyboard input.' }
    $cancel.SetFocus()
    Wait-Focus 'Cancel'
    $cancel.GetCurrentPattern([InvokePattern]::Pattern).Invoke()
    $null = Wait-Control ([ControlType]::Button) '^Keep working$'
    Wait-Focus 'Keep working'
    [System.Windows.Forms.SendKeys]::SendWait('{ESC}')
    Wait-Focus 'Cancel'
    if (!$script:app.CloseMainWindow()) { throw 'Could not request a native window close.' }
    Press-Button '^Keep working$'
    Check-Field '^Character name' 'Edited acceptance sheet'
    Press-Button '^Save character$'
    Press-Button '^Duplicate Edited acceptance sheet$'
    $deleteCopy = '^Delete Edited acceptance sheet \(copy\)$'
    Press-Button $deleteCopy
    Press-Button '^Keep working$'
    Press-Button $deleteCopy
    Press-Button '^Delete character$'
    $null = Wait-Control ([ControlType]::Button) '^Duplicate Edited acceptance sheet$'
    $until = [DateTime]::UtcNow.AddSeconds(10)
    while ($null -ne (Find-Control ([ControlType]::Button) $deleteCopy)) {
        if ([DateTime]::UtcNow -ge $until) { throw 'Deleted copy remains in the library.' }
        Start-Sleep -Milliseconds 100
    }
    Close-Builder
    Write-Host 'Verified the installed Windows application through UI Automation with outbound traffic blocked: create, save, close, reopen, edit, duplicate, confirmed deletion draft handling, pack preview, activation and persistent build mismatch.'
} finally {
    if ($null -ne $script:app -and !$script:app.HasExited) { $script:app.Kill() }
    foreach ($rule in $rules) { Remove-NetFirewallRule -Name $rule }
}
