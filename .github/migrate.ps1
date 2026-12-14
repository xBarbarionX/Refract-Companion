# Runs on a disposable hosted Windows runner only, after signature and download verification.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') { throw 'Use a disposable GitHub-hosted runner' }
$root = Join-Path $env:RUNNER_TEMP ([guid]::NewGuid().ToString('N'))
$env:LOCALAPPDATA = Join-Path $root 'Profile'
$data = Join-Path $env:LOCALAPPDATA 'RefractCompanionRust'
New-Item -Type Directory -Path $data -Force | Out-Null
$target = Join-Path $root 'Refract-Companion.exe'
$cache = Join-Path $data 'updates'
$reader = Join-Path $cache 'ReleaseReader-2.1.35.exe'
$settings = Join-Path $data 'theme.json'
'{"dark":false,"compact":true,"cpu_limit":79.0,"gpu_limit":83.0,"minimise_to_tray":false}' | Set-Content $settings
Set-Content (Join-Path $data 'tour-v1.done') '1'
$expected = (Get-FileHash ./Refract-Companion.exe).Hash
Invoke-WebRequest 'https://github.com/xBarbarionX/Refract-Companion/releases/download/v2.1.35/Refract-Companion.exe' -OutFile $target
if ((Get-FileHash $target).Hash -ne 'F2C4CB36B59B208D55BC3FFF962263CB3A12F47455F5CA93BC7E701607A5664C') { throw 'Unexpected 2.1.35 binary' }
# Hosted Windows sessions may expose only legacy OpenGL. Use the runner's
# signed MSYS2 packages for this disposable graphical test process alone.
$msys = 'C:\msys64'
& "$msys\usr\bin\bash.exe" -lc 'pacman -Sy --needed --noconfirm mingw-w64-x86_64-mesa'
if ($LASTEXITCODE) { throw 'Could not install the signed test graphics package' }
$bin = "$msys\mingw64\bin"
Copy-Item "$bin\opengl32.dll" $root
Copy-Item "$bin\libgallium_wgl.dll" $root
$env:PATH = "$bin;$env:PATH"
$env:GALLIUM_DRIVER = 'llvmpipe'
$old = Start-Process $target -WorkingDirectory $root -PassThru
for ($i=0; $i -lt 240; $i++) {
    if ($old.HasExited) { throw "2.1.35 exited before staging with code $($old.ExitCode)" }
    if ((Test-Path "$cache/release.txt") -and (Test-Path "$cache/ready.bin")) { break }
    Start-Sleep -Milliseconds 250
}
if (!(Test-Path $reader) -or (Get-FileHash "$cache/ready.bin").Hash -ne $expected) { throw 'Old application did not stage verified standalone EXE' }
Write-Host '2.1.35 staged the independently verified 2.1.36 EXE'
$helper = Start-Process $reader -ArgumentList @('install',('"' + $target + '"'),$old.Id,'2.1.36') -RedirectStandardOutput "$root/handshake" -PassThru
for ($i=0; $i -lt 100; $i++) {
    if ($helper.HasExited) { throw 'Installer did not accept signed upgrade' }
    if ((Get-Content "$root/handshake" -Raw) -match 'READY') { break }
    Start-Sleep -Milliseconds 100
}
if ($i -eq 100) { throw 'No READY handshake' }
$old.Refresh()
if (!$old.CloseMainWindow() -or !$old.WaitForExit(20000)) { throw 'Old window did not exit' }
if (!$helper.WaitForExit(45000) -or $helper.ExitCode -ne 0) { throw 'Installer failed' }
if ((Get-FileHash $target).Hash -ne $expected -or (Get-Content "$cache/last-version" -Raw).Trim() -ne '2.1.36') { throw 'Restart not confirmed' }
if ((Get-ChildItem "$root/*.bak") -or (Get-ChildItem "$cache/started-*") -or (Test-Path "$cache/ready.bin") -or (Test-Path "$cache/release.txt")) { throw 'Backup or cache left behind' }
$t = Get-Content $settings -Raw | ConvertFrom-Json
if ($t.dark -or !$t.compact -or $t.cpu_limit -ne 79 -or $t.gpu_limit -ne 83) { throw 'Preferences changed' }
$next = Get-Process -Name Refract-Companion | Where-Object { $_.Path -eq $target }
if (!$next -or $next.HasExited) { throw 'No live replacement process' }
Write-Host 'Old installer verified signature, restarted 2.1.36, preserved preferences and cleared the backup'
$null = $next.CloseMainWindow()
