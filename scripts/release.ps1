# Cuts a release that installed copies pick up on their own:
#   .\scripts\release.ps1 0.1.2 "Apa yang baru"
# Bumps the version, builds the signed installer, commits, tags and publishes a
# GitHub release with the installer, its signature, latest.json and a portable zip.
# Needs the signing key at %USERPROFILE%\.tauri\notchy.key (never commit it).
param(
    [Parameter(Mandatory)][string]$Version,
    [string]$Notes = ""
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
Set-Location $root

if (git status --porcelain) { throw "Commit or stash your changes first." }

# 1. Version, in all three places.
$files = @{
    "package.json"              = '("version":\s*")[^"]+(")'
    "src-tauri/tauri.conf.json" = '("version":\s*")[^"]+(")'
    "src-tauri/Cargo.toml"      = '(?m)^(version = ")[^"]+(")'
}
foreach ($f in $files.Keys) {
    $text = [IO.File]::ReadAllText("$root/$f")
    [IO.File]::WriteAllText("$root/$f", ([regex]$files[$f]).Replace($text, "`${1}$Version`${2}", 1))
}
# README badges carry their numbers: GitHub's image proxy gives up on shields.io's
# live GitHub badges (504), but static ones always load.
$downloads = (gh api repos/RamantyaDS/Notchy/releases --paginate --jq '.[].assets[].download_count' | Measure-Object -Sum).Sum
$count = if ($downloads -lt 1000) { "$downloads" } elseif ($downloads -lt 10000) { "{0:0.#}k" -f ($downloads / 1000) } else { "{0:0}k" -f ($downloads / 1000) }
$count = $count.Replace(",", ".")
$readme = [IO.File]::ReadAllText("$root/README.md")
$readme = $readme -replace 'badge/download-[^-?]+-000000', "badge/download-v$Version-000000"
$readme = $readme -replace 'badge/downloads-[^-?]+-000000', "badge/downloads-$count-000000"
[IO.File]::WriteAllText("$root/README.md", $readme)

# 2. Build. The watchdog would restart Notchy mid-build and lock the exe, so pause it.
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content "$env:USERPROFILE\.tauri\notchy.key" -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""
$watchdog = Get-ScheduledTask "Notchy Watchdog" -ErrorAction SilentlyContinue
if ($watchdog) { Disable-ScheduledTask "Notchy Watchdog" | Out-Null }
Stop-Process -Name notchy -ErrorAction SilentlyContinue
try {
    npm run tauri build -- --no-bundle
    if ($LASTEXITCODE) { throw "Build failed." }
    # Portable: the plain exe, zipped before packing, because packing marks this
    # very file as installed (and the installed kind would try to run an installer).
    # The antivirus scans the fresh exe and holds it meanwhile, hence the retries.
    $exe = "$root\src-tauri\target\release\notchy.exe"
    if ([IO.File]::ReadAllText($exe, [Text.Encoding]::ASCII).Contains("__TAURI_BUNDLE_TYPE_VAR_NSS")) { throw "notchy.exe is marked as installed; not fit for the portable zip." }
    $portable = "$root\src-tauri\target\release\portable\Notchy_${Version}_x64-portable.zip"
    New-Item -ItemType Directory -Force (Split-Path $portable) | Out-Null
    foreach ($try in 1..5) {
        Start-Sleep -Seconds 20
        # Compress-Archive only reports a locked file, so make that a real failure.
        try { Compress-Archive -Path $exe -DestinationPath $portable -Force -ErrorAction Stop; break }
        catch { if ($try -eq 5) { throw } }
    }
    if (-not (Test-Path $portable)) { throw "Making the portable zip failed." }
    # Same antivirus hold (os error 1224 when packing), so retry the packing alone.
    # First the all-users installer (Program Files, asks for an administrator once),
    # for laptops whose user isn't an admin; then the usual per-user one, which is
    # what updates use. Both come out under the same name, hence the rename.
    $nsis = "$root\src-tauri\target\release\bundle\nsis"
    $allUsers = "$nsis\Notchy_${Version}_x64-allusers-setup.exe"
    $allUsersConf = Join-Path $env:TEMP "notchy-allusers.json"
    [IO.File]::WriteAllText($allUsersConf, '{"bundle":{"createUpdaterArtifacts":false,"windows":{"nsis":{"installMode":"perMachine"}}}}')
    foreach ($try in 1..5) {
        Start-Sleep -Seconds 20
        npm run tauri -- bundle --bundles nsis --config $allUsersConf
        if (-not $LASTEXITCODE) { break }
        if ($try -eq 5) { throw "Packing the all-users installer failed." }
    }
    Move-Item -Force "$nsis\Notchy_${Version}_x64-setup.exe" $allUsers
    foreach ($try in 1..5) {
        Start-Sleep -Seconds 20
        npm run tauri -- bundle --bundles nsis
        if (-not $LASTEXITCODE) { break }
        if ($try -eq 5) { throw "Packing the installer failed." }
    }
} finally {
    Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = "`"$root\src-tauri\target\release\notchy.exe`"" } | Out-Null
    if ($watchdog) { Enable-ScheduledTask "Notchy Watchdog" | Out-Null }
}

# 3. latest.json: what installed copies check.
$name = "Notchy_${Version}_x64-setup.exe"
$setup = "$root\src-tauri\target\release\bundle\nsis\$name"
$latest = "$root\src-tauri\target\release\bundle\nsis\latest.json"
$json = @{
    version   = $Version
    notes     = $Notes
    pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    platforms = @{
        "windows-x86_64" = @{
            signature = (Get-Content "$setup.sig" -Raw).Trim()
            url       = "https://github.com/RamantyaDS/Notchy/releases/download/v$Version/$name"
        }
    }
} | ConvertTo-Json -Depth 4
[IO.File]::WriteAllText($latest, $json)  # no BOM
# 4. Publish.
git add package.json src-tauri/tauri.conf.json src-tauri/Cargo.toml src-tauri/Cargo.lock README.md
git commit -m "Release $Version"
git tag "v$Version"
git push origin HEAD "v$Version"
# The fingerprints go in the release notes, so anyone can check their download.
$sha = (Get-FileHash $setup -Algorithm SHA256).Hash.ToLower()
$zipSha = (Get-FileHash $portable -Algorithm SHA256).Hash.ToLower()
$zipName = Split-Path $portable -Leaf
$allSha = (Get-FileHash $allUsers -Algorithm SHA256).Hash.ToLower()
$allName = Split-Path $allUsers -Leaf
$page = "$Notes`n`n**Portable** (tanpa instal, tanpa update otomatis): ``$zipName```n`n**Untuk semua user** (dipasang admin sekali ke Program Files, tanpa update otomatis): ``$allName```n`n**SHA-256**`n- ``$name``: ``$sha```n- ``$allName``: ``$allSha```n- ``$zipName``: ``$zipSha``"
# Through a file: Windows PowerShell mangles double quotes inside native arguments,
# which broke `--notes` for v0.3.0 (the tag was pushed but no release was made).
$pageFile = Join-Path $env:TEMP "notchy-release-notes.md"
[IO.File]::WriteAllText($pageFile, $page)
gh release create "v$Version" $setup "$setup.sig" $latest $portable $allUsers --title "Notchy $Version" --notes-file $pageFile
if ($LASTEXITCODE -ne 0) { throw "gh release create failed; the tag is pushed, create the release by hand." }
Write-Host "Released v$Version. Installed copies (v0.2.1+) pick it up within an hour, after waking from sleep, or on their next start."
