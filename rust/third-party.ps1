# Writes THIRD-PARTY.txt: the licences of everything that is built into pbo.exe (ADR-0013). The program carries the file inside
# and prints it with `pbo licenses`. With -Check nothing is written: it fails when the file no longer fits the program.
param([switch]$Check)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$target = 'x86_64-pc-windows-msvc'
$utf8 = New-Object Text.UTF8Encoding $false

$used = cargo tree -p pbo -e normal --target $target --prefix none -f '{p}' |
    ForEach-Object { ($_ -replace ' \(.*$', '').Trim() } | Where-Object { $_ -and $_ -notmatch '^pbo' } | Sort-Object -Unique
$meta = cargo metadata --format-version 1 --filter-platform $target | ConvertFrom-Json
$packages = @{}
foreach ($p in $meta.packages) { $packages["$($p.name) v$($p.version)"] = $p }

$list = New-Object Collections.Generic.List[string]
$texts = [ordered]@{}
function Add-Text([string]$whose, [string]$path) {
    $text = ([IO.File]::ReadAllText($path) -replace "`r`n", "`n").Trim()
    $key = ($text -replace '\s+', ' ').ToLowerInvariant()
    if (-not $texts.Contains($key)) { $texts[$key] = @{ Text = $text; Whose = New-Object Collections.Generic.List[string] } }
    if (-not $texts[$key].Whose.Contains($whose)) { $texts[$key].Whose.Add($whose) }
}

foreach ($name in $used) {
    $p = $packages[$name]
    if (-not $p) { throw "no metadata for $name" }
    $folder = Split-Path $p.manifest_path
    $files = @(Get-ChildItem $folder -File | Where-Object { $_.Name -match '^(LICEN[CS]E|COPYING|NOTICE|COPYRIGHT|UNLICENSE)' })
    $files += @(Get-ChildItem (Join-Path $folder 'fonts') -File -Filter *.txt -ErrorAction SilentlyContinue)
    # Some packages carry no text of their own. Where there is a choice they are used under Apache-2.0, whose text is below.
    $note = ''
    if ($files.Count -eq 0) {
        if ($p.license -match 'Apache-2\.0') { $note = '   (used under Apache-2.0)' }
        elseif ($p.license -eq 'BSL-1.0') { $note = '   (text: Boost Software License 1.0, below)' }
        else { throw "$name has no licence text: $($p.license)" }
    }
    $list.Add("$name   $($p.license)   $($p.repository)$note")
    foreach ($f in $files) { Add-Text $name $f.FullName }
}

$out = New-Object Text.StringBuilder
[void]$out.Append(@"
THIRD-PARTY SOFTWARE IN PBOSTUDIO

pbo.exe contains the work of others, used under the licences below.

1. PawnIO modules RyzenSMU.bin and AMDFamily17.bin, release 0.2.4, unchanged. LGPL-2.1.
   Source: https://github.com/namazso/PawnIO.Modules
2. Register addresses, message numbers and table positions from ZenStates-Core. GPL-3.0, the licence of PboStudio itself.
   Source: https://github.com/irusanov/ZenStates-Core
3. These Rust packages:

"@.Replace("`r`n", "`n"))
foreach ($l in $list) { [void]$out.Append("   $l`n") }
[void]$out.Append("`nPrime95 and y-cruncher are not part of PboStudio. They are fetched from their vendors and have terms of their own.`n")
Add-Text 'PawnIO modules' (Resolve-Path '..\external\ZenStates-Core\Resources\PawnIo\COPYING').Path
foreach ($t in $texts.Values) {
    [void]$out.Append("`n" + ('=' * 100) + "`n" + ($t.Whose -join ', ') + "`n" + ('-' * 100) + "`n" + $t.Text + "`n")
}
$new = $out.ToString()
$file = Join-Path $PSScriptRoot 'THIRD-PARTY.txt'
if ($Check) {
    $old = if (Test-Path $file) { [IO.File]::ReadAllText($file) -replace "`r`n", "`n" } else { '' }
    if ($old -ne $new) { Write-Host 'THIRD-PARTY.txt does not fit the program any more: run third-party.ps1'; exit 1 }
    Write-Host "$($used.Count) packages, $($texts.Count) licence texts"
    exit 0
}
[IO.File]::WriteAllText($file, $new, $utf8)
Write-Host "$($used.Count) packages, $($texts.Count) licence texts, $([int]($new.Length / 1024)) KB"
