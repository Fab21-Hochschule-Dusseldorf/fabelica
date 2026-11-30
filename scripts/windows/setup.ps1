# On the Windows build machine (scripts/windows-release.sh runs it over ssh): the source it sent
# unpacked to C:\b\fabelica, what earlier builds left (target, node_modules, ngspice) kept; the
# manual beside it; ngspice's DLLs fetched once, as the installer bundles them.
$ErrorActionPreference = "Stop"
$root = "C:\b\fabelica"
if (Test-Path $root) {
  Get-ChildItem $root -Force | Where-Object { $_.Name -notin @("node_modules", "src-tauri") } | Remove-Item -Recurse -Force
  Get-ChildItem "$root\src-tauri" -Force -ErrorAction SilentlyContinue | Where-Object { $_.Name -notin @("target", "ngspice") } | Remove-Item -Recurse -Force
}
New-Item -ItemType Directory -Force $root | Out-Null
tar -xzf C:\b\fabelica-src.tar.gz -C $root
if ($LASTEXITCODE -ne 0) { throw "the source did not unpack" }
tar -xzf C:\b\fabelica-manual.tar.gz -C "$root\src-tauri"
if ($LASTEXITCODE -ne 0 -or -not (Test-Path "$root\src-tauri\manual\index.html")) { throw "the manual did not unpack" }
if (-not (Test-Path "$root\src-tauri\ngspice\dll-vs\ngspice.dll")) {
  $z = "C:\Program Files\7-Zip\7z.exe"
  $base = "https://downloads.sourceforge.net/project/ngspice/ng-spice-rework/47"
  $t = "C:\b\ng"
  Remove-Item -Recurse -Force $t -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force $t | Out-Null
  $ProgressPreference = "SilentlyContinue"
  Invoke-WebRequest -Uri "$base/ngspice-47_dll_64.7z" -OutFile "$t\ngspice.7z" -UserAgent "Wget"
  Invoke-WebRequest -Uri "$base/ngspice-47_64.7z" -OutFile "$t\ngspice-console.7z" -UserAgent "Wget"
  & $z x "$t\ngspice.7z" "-o$t\tmp" | Out-Null
  # (ngspice.dll imports sndfile.dll and samplerate.dll, which only the console package has)
  & $z e "$t\ngspice-console.7z" Spice64/bin/sndfile.dll Spice64/bin/samplerate.dll "-o$t\tmp\Spice64_dll\dll-vs" | Out-Null
  Remove-Item -Recurse -Force "$root\src-tauri\ngspice" -ErrorAction SilentlyContinue
  Move-Item "$t\tmp\Spice64_dll" "$root\src-tauri\ngspice"
}
if (-not (Test-Path "$root\src-tauri\ngspice\dll-vs\ngspice.dll")) { throw "no ngspice.dll" }
