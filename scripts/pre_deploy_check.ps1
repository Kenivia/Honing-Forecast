# Ensure script stops on errors
$ErrorActionPreference = "Stop"

# Get current branch
$branch = git rev-parse --abbrev-ref HEAD

if ($branch.Trim() -ne "main") {
    Write-Host "Must be on main to deploy."
    exit 1
}

# Check for any local changes (staged, unstaged, untracked)
$status = git status --porcelain

if (-not [string]::IsNullOrWhiteSpace($status)) {
    Write-Host "There are uncommitted changes:"
    Write-Host $status
    exit 1
}

# dist/ is served as committed: a staging build (.env.staging) must not reach production
if (Get-ChildItem dist/assets/*.js | Select-String -SimpleMatch "test-api.honing-forecast.com" -List) {
    Write-Host "dist/ is a staging build: run pnpm no-test-build and commit it."
    exit 1
}

Write-Host "Git checks passed."
exit 0