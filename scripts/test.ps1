# Runs every check. Stops at the first failure.
$ErrorActionPreference = 'Stop'
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"

function Step([scriptblock]$command) {
    & $command
    if ($LASTEXITCODE -ne 0) { throw "failed: $command" }
}

Push-Location (Split-Path $PSScriptRoot)
try {
    Step { cargo fmt --check }
    Step { cargo clippy --all-targets --locked -- -D warnings }
    Step { cargo test --locked }
    Set-Location app
    Step { npm ci }
    Step { npm test }
    Step { cargo test --locked --manifest-path src-tauri/Cargo.toml }
} finally { Pop-Location }
