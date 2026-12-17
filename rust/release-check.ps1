# What has to pass before a release of the Rust version. It goes the way a person goes who has just downloaded the program: an empty
# folder, the program alone, its own setup, and then every load Auto starts. Each step is here because a release went out
# without it once. It changes no value of the processor; it needs the network and takes a few minutes.
#
#   powershell -ExecutionPolicy Bypass -File rust\release-check.ps1
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

function Step([string]$name, [scriptblock]$what) {
    Write-Host "== $name"
    $global:LASTEXITCODE = 0
    & $what
    if ($LASTEXITCODE -ne 0) { Write-Host "FAILED: $name" -ForegroundColor Red; exit 1 }
}

Step 'format' { cargo fmt --all --check }
Step 'lints' { cargo clippy --workspace --all-targets -- -D warnings }
Step 'tests (the whole of Auto on simulated cores among them)' { cargo test --workspace --quiet }
Step 'every address serves the file its checksum is of' { cargo test -p pbo --quiet -- --ignored every_address_serves }
Step 'the licences of everything built in are in THIRD-PARTY.txt' { powershell -NoProfile -ExecutionPolicy Bypass -File third-party.ps1 -Check }
Step 'release build' { cargo build --release }

$fresh = Join-Path ([IO.Path]::GetTempPath()) ("pbo-release-check-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $fresh | Out-Null
try {
    Copy-Item target\release\pbo.exe $fresh
    $program = Join-Path $fresh 'pbo.exe'
    $version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
    Step "the program says it is $version" {
        $says = (& $program version) -join "`n"
        if ($says -notmatch [regex]::Escape($version)) { Write-Host $says; $global:LASTEXITCODE = 1 }
    }
    Step 'it carries the licence texts' {
        $text = (& $program licenses) -join "`n"
        if ($text.Length -lt 200000 -or $text -notmatch 'GNU GENERAL PUBLIC LICENSE' -or $text -notmatch 'LESSER GENERAL PUBLIC') { $global:LASTEXITCODE = 1 }
    }
    Step 'an agent can talk to it' {
        $answer = '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' | & $program mcp
        if ($answer -notmatch 'pbo_start_auto') { $global:LASTEXITCODE = 1 }
    }
    Step 'setup in an empty folder' { & $program setup all }
    $env:PBO_ENGINES = Join-Path $fresh 'engines'
    Step 'every load of Auto runs, with what the setup installed' {
        cargo test -p pbo --quiet -- --ignored --nocapture every_load_of_auto
    }
    Step 'the changelog has this version' {
        if (-not (Select-String -Path ..\docs\rust\CHANGELOG.md -Pattern ('^## ' + [regex]::Escape($version) + ' ') -Quiet)) {
            $global:LASTEXITCODE = 1
        }
    }
}
finally {
    Remove-Item Env:PBO_ENGINES -ErrorAction SilentlyContinue
    Remove-Item $fresh -Recurse -Force -ErrorAction SilentlyContinue
}
Write-Host 'All passed. Still to do by hand: a whole Auto on a real processor with this build.' -ForegroundColor Green
