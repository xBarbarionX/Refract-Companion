param(
    [ValidateRange(10,600)][int]$Seconds = 60,
    [ValidateSet("Visible","Hidden","Minimised","Unspecified")][string]$Mode = "Unspecified"
)
$ErrorActionPreference = 'Stop'
$processes = @(Get-Process -Name "Refract Companion","refract-companion" -ErrorAction SilentlyContinue)
if ($processes.Count -ne 1) { throw "Start exactly one copy of Refract Companion first." }
$p = $processes[0]
if (-not ('RefractDashboard' -as [type])) {
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class RefractDashboard {
    delegate bool Callback(IntPtr hwnd, IntPtr arg);
    [DllImport("user32.dll")] static extern bool EnumWindows(Callback cb, IntPtr arg);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd,out uint pid);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr GetProp(IntPtr hwnd,string key);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr hwnd);
    public static string State(int id) {
        int count=0;
        string state="Unknown";
        EnumWindows(delegate(IntPtr h,IntPtr arg){
            uint owner;
            GetWindowThreadProcessId(h,out owner);
            if(owner!=id)return true;
            long tag=GetProp(h,"RefractCompanion.Dashboard.v1").ToInt64();
            if(tag!=1 && tag!=2)return true;
            count++;
            bool visible=IsWindowVisible(h);
            if(visible && IsIconic(h)) state="Minimised";
            else if(!visible && tag==2) state="Hidden";
            else if(visible && tag==1) state="Visible";
            return true;
        },IntPtr.Zero);
        return count==1?state:"Unknown";
    }
}
"@
}
function Confirm-WindowMode {
    $p.Refresh()
    if ($p.HasExited) { throw "Refract Companion exited during the benchmark." }
    $actual = [RefractDashboard]::State($p.Id)
    if ($actual -eq 'Unknown') { throw "Dashboard not identified or in transition. Use Companion 2.1.5 or later and retry." }
    if ($actual -ne $Mode) { throw "Expected $Mode, detected $actual. Restore or hide the dashboard, then retry." }
}
if ($Mode -eq 'Unspecified') { $Mode = [RefractDashboard]::State($p.Id) }

Confirm-WindowMode
$rows = @()
$previous = $p.CPU
$clock = [Diagnostics.Stopwatch]::StartNew()
$last = 0.0
while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
    Start-Sleep -Seconds 2
    Confirm-WindowMode
    $now = $clock.Elapsed.TotalSeconds
    $cpu = $p.CPU
    $rows += [pscustomobject]@{
        Mode = $Mode
        Seconds = [math]::Round($now,2)
        CPUPercent = [math]::Round(100*($cpu-$previous)/($now-$last)/[Environment]::ProcessorCount,3)
        WorkingSetMiB = [math]::Round($p.WorkingSet64/1MB,2)
        PrivateMiB = [math]::Round($p.PrivateMemorySize64/1MB,2)
    }
    $previous = $cpu
    $last = $now
}
$out = Join-Path (Split-Path -Parent $PSScriptRoot) ('benchmark-'+$Mode+'-'+(Get-Date -Format yyyyMMdd-HHmmss)+'.csv')
$rows | Export-Csv -NoTypeInformation $out
$rows | Measure-Object CPUPercent,WorkingSetMiB,PrivateMiB -Average -Maximum | Format-Table
Write-Host $out
if ($Mode -eq 'Hidden') {
    $avg = ($rows | Measure-Object CPUPercent -Average).Average
    Write-Host ('Hidden CPU: {0:F3}% average (target < 1%).' -f $avg)
    if ($avg -ge 1) { exit 2 }
}


