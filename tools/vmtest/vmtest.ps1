<#
  Steam Update All: Windows check WITHOUT Steam (for a test VM).

  Phases:
    auto    Automated install / status / uninstall checks (no dialogs), then sets up a fake
            Steam folder so the double-click dialogs can be tried by hand.
    finish  After the manual double-click test: checks that uninstall left nothing behind,
            then removes the fake Steam folder and its registry entry.

  Results go to results-<phase>.txt next to this script.
  This script refuses to run if a real Steam is installed on this machine.
#>
param([Parameter(Mandatory)][ValidateSet("auto", "finish")][string]$Phase)

$ErrorActionPreference = "Stop"
$Here     = Split-Path -Parent $MyInvocation.MyCommand.Path
$Work     = Join-Path $env:TEMP "sua-vmtest"
$Exe      = Join-Path $Work "steam-update-all.exe"
$Fake     = Join-Path $env:TEMP "sua-fake-steam"
$SteamKey = "HKCU:\Software\Valve\Steam"
$RunKey   = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
$Marker   = Join-Path $Work "created-valve-key.txt"
$Installed = Join-Path $env:LOCALAPPDATA "Programs\SteamUpdateAll\steam-update-all.exe"
$StateFile = Join-Path $env:APPDATA "SteamUpdateAll\state.json"
$Results  = Join-Path $Here "results-$Phase.txt"
$script:Fails = 0
$Lines = New-Object System.Collections.Generic.List[string]

function Log([string]$Text) {
    $Lines.Add($Text); Write-Host $Text
    try { Add-Content -Encoding UTF8 -Path $Results -Value $Text } catch { Write-Host "(could not write ${Results}: $_)" }
}
function Check([string]$Name, [bool]$Ok, [string]$Detail = "") {
    if ($Ok) { Log "PASS  $Name" } else { $script:Fails++; Log "FAIL  $Name  $Detail" }
}
function Save { }  # every line is already written as it happens

# Runs the program without dialogs; returns exit code and output. Waits for that one
# process only (Start-Process -Wait would also wait for the background helper it starts).
function Sua([string[]]$ArgList) {
    $out = Join-Path $Work "out-$([guid]::NewGuid()).txt"; $err = Join-Path $Work "err-$([guid]::NewGuid()).txt"
    $env:STEAM_UPDATE_ALL_NO_DIALOGS = "1"
    $opts = @{
        FilePath = $Exe; NoNewWindow = $true; PassThru = $true
        RedirectStandardOutput = $out; RedirectStandardError = $err
    }
    # Start-Process rejects an empty -ArgumentList, so only pass it when there are arguments.
    if ($ArgList.Count -gt 0) { $opts.ArgumentList = $ArgList }
    $p = Start-Process @opts
    $null = $p.Handle   # without this, PowerShell reports no exit code for -PassThru processes
    $done = $p.WaitForExit(60000)
    Remove-Item Env:\STEAM_UPDATE_ALL_NO_DIALOGS
    if (-not $done) {
        $p.Kill()
        return [pscustomobject]@{ Code = -1; Out = ""; Err = "timed out after 60 s: $($ArgList -join ' ')" }
    }
    Start-Sleep -Milliseconds 300
    [pscustomobject]@{
        Code = $p.ExitCode
        Out  = (Get-Content -Raw $out -ErrorAction SilentlyContinue) + ""
        Err  = (Get-Content -Raw $err -ErrorAction SilentlyContinue) + ""
    }
}

# Removes everything this test (or a stuck earlier run) may have left behind.
function Cleanup {
    Get-Process -Name steam-update-all -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Milliseconds 500
    Remove-ItemProperty -Path $RunKey -Name SteamUpdateAll -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $Fake -ErrorAction SilentlyContinue
    if (Test-Path $Marker) { Remove-Item -Recurse -Force "HKCU:\Software\Valve" -ErrorAction SilentlyContinue }
    elseif ((Get-ItemProperty -Path $SteamKey -Name SteamPath -ErrorAction SilentlyContinue).SteamPath -eq $Fake) {
        Remove-ItemProperty -Path $SteamKey -Name SteamPath -ErrorAction SilentlyContinue
    }
    foreach ($d in @((Split-Path $StateFile), (Split-Path $Installed), $Work)) {
        Remove-Item -Recurse -Force $d -ErrorAction SilentlyContinue
    }
}

function RunValue { (Get-ItemProperty -Path $RunKey -Name SteamUpdateAll -ErrorAction SilentlyContinue).SteamUpdateAll }
function Helpers { @(Get-Process -Name steam-update-all -ErrorAction SilentlyContinue) }

Remove-Item -Force $Results -ErrorAction SilentlyContinue
Log "Steam Update All VM check, phase '$Phase', $(Get-Date -Format s)"
Log "Script folder: $Here"
trap {
    Log "ERROR at line $($_.InvocationInfo.ScriptLineNumber): $($_.Exception.Message)"
    Log "  $($_.InvocationInfo.Line.Trim())"
    exit 99
}
Log "Windows $([Environment]::OSVersion.Version), user profile $env:USERPROFILE"

# ---- safety: never run where a real Steam is installed --------------------------------
$realSteam = (Test-Path "C:\Program Files (x86)\Steam\steam.exe") -or (Test-Path "C:\Program Files\Steam\steam.exe")
$regPath = (Get-ItemProperty -Path $SteamKey -Name SteamPath -ErrorAction SilentlyContinue).SteamPath
if ($regPath -and ($regPath -ne $Fake) -and ($regPath -ne $Fake.Replace('\', '/'))) { $realSteam = $true }
if ($realSteam) {
    Log "STOP  A real Steam is installed here. This check is only for a machine without Steam."
    Save; exit 2
}

if ($Phase -eq "auto") {
    Cleanup   # leftovers from an earlier, interrupted run
    New-Item -ItemType Directory -Force -Path $Work | Out-Null
    Copy-Item -Force (Join-Path $Here "steam-update-all.exe") $Exe
    Log "SHA256 $((Get-FileHash $Exe).Hash)"

    # 1. Without any Steam
    $r = Sua @("--version");  Check "version prints"            ($r.Code -eq 0 -and $r.Out.Trim() -match '^\d+\.\d+\.\d+$') $r.Out
    $r = Sua @();             Check "no arguments shows help"   ($r.Code -eq 0 -and $r.Out -match "Usage:") $r.Out
    $r = Sua @("explode");    Check "bad command fails"         ($r.Code -ne 0 -and $r.Err -match "unknown command") $r.Err
    $r = Sua @("status");     Check "status without Steam"      ($r.Code -eq 0 -and $r.Out -match "Steam folder:\s+not found") $r.Out
    $r = Sua @("install");    Check "install refuses without Steam" ($r.Code -ne 0 -and $r.Err -match "Couldn't find Steam") $r.Err
    Check "nothing installed after refusal" (-not (Test-Path $Installed) -and -not (RunValue))

    # 2. Fake Steam folder, announced the way Steam does it (registry SteamPath)
    New-Item -ItemType Directory -Force -Path (Join-Path $Fake "steamapps") | Out-Null
    if (-not (Test-Path "HKCU:\Software\Valve")) {
        "valve" | Set-Content $Marker
        New-Item -Path "HKCU:\Software\Valve" | Out-Null
    }
    if (-not (Test-Path $SteamKey)) { New-Item -Path $SteamKey | Out-Null }
    Set-ItemProperty -Path $SteamKey -Name SteamPath -Value $Fake

    $r = Sua @("status");  Check "status finds the Steam folder" ($r.Out -match [regex]::Escape($Fake)) $r.Out
    $r = Sua @("install")
    Check "install succeeds"            ($r.Code -eq 0 -and $r.Out -match "installed and running") ($r.Out + $r.Err)
    Check "install says restart Steam"  ($r.Out -match "Restart Steam once") $r.Out
    Check "program copied"              (Test-Path $Installed)
    Check "debug flag created"          (Test-Path (Join-Path $Fake ".cef-enable-remote-debugging"))
    Check "state saved"                 (Test-Path $StateFile)
    Check "starts at login (Run key)"   ((RunValue) -eq "`"$Installed`" run") "got: $(RunValue)"
    Start-Sleep -Seconds 2
    Check "helper running in background" ((Helpers).Count -ge 1) "processes: $((Helpers).Count)"
    $r = Sua @("status")
    Check "status: installed"           ($r.Out -match "Installed:\s+yes" -and $r.Out -match "Starts at login:\s+yes") $r.Out
    Check "status: Steam not reachable" ($r.Out -match "Steam reachable:\s+no") $r.Out

    $r = Sua @("install")
    Check "reinstall works"             ($r.Code -eq 0) ($r.Out + $r.Err)
    Start-Sleep -Seconds 2
    Check "only one helper after reinstall" ((Helpers).Count -eq 1) "processes: $((Helpers).Count)"

    $r = Sua @("uninstall")
    Check "uninstall succeeds"          ($r.Code -eq 0 -and $r.Out -match "uninstalled") ($r.Out + $r.Err)
    Check "uninstall removed debug flag" (-not (Test-Path (Join-Path $Fake ".cef-enable-remote-debugging")))
    Check "Run key removed"             (-not (RunValue))
    Check "program removed"             (-not (Test-Path $Installed))
    Check "state removed"               (-not (Test-Path $StateFile))
    Start-Sleep -Seconds 1
    Check "helper stopped"              ((Helpers).Count -eq 0) "processes: $((Helpers).Count)"

    # 3. A flag that was already there (like Decky's) must survive uninstall
    "" | Set-Content (Join-Path $Fake ".cef-enable-remote-debugging")
    $r = Sua @("install")
    Check "install with existing flag: no restart needed" ($r.Code -eq 0 -and $r.Out -notmatch "Restart Steam") $r.Out
    $r = Sua @("uninstall")
    Check "uninstall keeps a flag it didn't create" ((Test-Path (Join-Path $Fake ".cef-enable-remote-debugging")) -and $r.Out -match "Left Steam's debug flag") $r.Out
    Remove-Item -Force (Join-Path $Fake ".cef-enable-remote-debugging")

    Log ""
    Log "Automated checks: $(if ($script:Fails) { "$script:Fails FAILED" } else { 'all passed' })."
    Log "Fake Steam left in place for the manual dialog test. Program copy: $Exe"
    Save
    Start-Process explorer.exe $Work
    exit $script:Fails
}

if ($Phase -eq "finish") {
    Check "Run key gone"         (-not (RunValue)) "got: $(RunValue)"
    Check "program removed"      (-not (Test-Path $Installed))
    Check "state removed"        (-not (Test-Path $StateFile))
    Check "debug flag removed"   (-not (Test-Path (Join-Path $Fake ".cef-enable-remote-debugging")))
    Check "no helper running"    ((Helpers).Count -eq 0) "processes: $((Helpers).Count)"
    Check "settings folder gone or empty" (-not (Test-Path (Split-Path $StateFile)) -or -not (Get-ChildItem (Split-Path $StateFile)))

    # Clean up everything this test created.
    Cleanup
    Check "cleanup: fake Steam gone"     (-not (Test-Path $Fake))
    Check "cleanup: registry entry gone" (-not (Get-ItemProperty -Path $SteamKey -Name SteamPath -ErrorAction SilentlyContinue))
    Check "cleanup: work folder gone"    (-not (Test-Path $Work))
    Log ""
    Log "Finish checks: $(if ($script:Fails) { "$script:Fails FAILED" } else { 'all passed' }). The VM is back as it was."
    Save
    exit $script:Fails
}
