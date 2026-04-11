# OpenCryptor - .crypto file analysis script
# Usage: .\analyze-crypto.ps1 -Path "C:\path\to\file.crypto"

param(
  [Parameter(Mandatory = $true)]
  [string]$Path
)

if (-not (Test-Path $Path)) {
  Write-Error "File not found: $Path"
  exit 1
}

$filename = [System.IO.Path]::GetFileName($Path)
Write-Host "=== $filename ===" -ForegroundColor Cyan

$fs = [System.IO.FileStream]::new($Path, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::ReadWrite)
$len = $fs.Length

if ($len -gt 1GB) {
  Write-Host "File Size: $len bytes ($([math]::Round($len/1GB, 2)) GB)"
}
elseif ($len -gt 1MB) {
  Write-Host "File Size: $len bytes ($([math]::Round($len/1MB, 2)) MB)"
}
else {
  Write-Host "File Size: $len bytes ($([math]::Round($len/1KB, 2)) KB)"
}

# Read file header
$head = New-Object byte[] 16
[void]$fs.Read($head, 0, 16)
$magic = [Text.Encoding]::ASCII.GetString($head, 0, 4)
Write-Host "Magic: $magic" -NoNewline
if ($magic -eq "MPE1") {
  Write-Host " OK" -ForegroundColor Green
}
else {
  Write-Host " FAIL (expected MPE1)" -ForegroundColor Red
  Write-Host "First 16 bytes (hex): $([BitConverter]::ToString($head))"
}

# Read last 8 bytes
[void]$fs.Seek(-8, [System.IO.SeekOrigin]::End)
$last8 = New-Object byte[] 8
[void]$fs.Read($last8, 0, 8)
$sizeTag = [Text.Encoding]::ASCII.GetString($last8, 0, 4)
$locatorSize = [BitConverter]::ToUInt32($last8, 4)
Write-Host "SizeTag: $sizeTag" -NoNewline
if ($sizeTag -eq "DLSZ") {
  Write-Host " OK" -ForegroundColor Green
}
else {
  Write-Host " FAIL (expected DLSZ)" -ForegroundColor Red
}
Write-Host "LocatorSize: $locatorSize bytes"

if ($locatorSize -eq 0 -or $locatorSize -gt $len) {
  Write-Host "Invalid locator size!" -ForegroundColor Red
  $fs.Close()
  exit 1
}

# Read Locator
[void]$fs.Seek(-$locatorSize, [System.IO.SeekOrigin]::End)
$locator = New-Object byte[] $locatorSize
[void]$fs.Read($locator, 0, $locatorSize)
$fs.Close()

$locatorTag = [Text.Encoding]::ASCII.GetString($locator, 0, 4)
Write-Host "LocatorTag: $locatorTag" -NoNewline
if ($locatorTag -eq "HLCT") {
  Write-Host " OK" -ForegroundColor Green
}
else {
  Write-Host " FAIL (expected HLCT)" -ForegroundColor Red
}

$hex = [BitConverter]::ToString($locator) -replace '-', ''

# Salt (MSLT = 4D534C54)
$msltIdx = $hex.IndexOf("4D534C54") / 2
if ($msltIdx -ge 0) {
  $salt = $locator[($msltIdx + 4)..($msltIdx + 19)]
  Write-Host "Salt: $([BitConverter]::ToString($salt))"
}
else {
  Write-Host "Salt: not found" -ForegroundColor Yellow
}

# Hint (PSHN = 5053484E)
$pshnIdx = $hex.IndexOf("5053484E") / 2
if ($pshnIdx -ge 0) {
  $hintLen = [BitConverter]::ToUInt16($locator, $pshnIdx + 4)
  if ($hintLen -gt 0) {
    $hint = [Text.Encoding]::UTF8.GetString($locator, $pshnIdx + 6, $hintLen)
    Write-Host "Hint: $hint"
  }
  else {
    Write-Host "Hint: (empty)"
  }
}
else {
  Write-Host "Hint: not found" -ForegroundColor Yellow
}

# Flags (DFLG = 44464C47)
$dflgIdx = $hex.IndexOf("44464C47") / 2
if ($dflgIdx -ge 0) {
  $flags = [BitConverter]::ToUInt32($locator, $dflgIdx + 4)
  Write-Host "Flags: 0x$($flags.ToString('X8'))"
    
  # Parse Flags
  $encFiles = ($flags -band 0x01) -ne 0
  $encDir = ($flags -band 0x02) -ne 0
  $hmacFiles = ($flags -band 0x04) -ne 0
  $hmacDir = ($flags -band 0x08) -ne 0
  $compress = ($flags -band 0x10) -ne 0
  $aes = ($flags -shr 8) -band 0xFF
  $aesStr = switch ($aes) { 1 { "128-bit" } 2 { "192-bit" } 3 { "256-bit" } default { "unknown" } }
    
  Write-Host "  Encrypt Files: $encFiles"
  Write-Host "  Encrypt Directory: $encDir"
  Write-Host "  HMAC Files: $hmacFiles"
  Write-Host "  HMAC Directory: $hmacDir"
  Write-Host "  Compress: $compress"
  Write-Host "  AES: $aesStr"
}
else {
  Write-Host "Flags: not found" -ForegroundColor Yellow
}

# Directory Location (DLCT = 444C4354)
$dlctIdx = $hex.IndexOf("444C4354") / 2
if ($dlctIdx -ge 0) {
  $dirPos = [BitConverter]::ToUInt64($locator, $dlctIdx + 4)
  $dirSize = [BitConverter]::ToUInt64($locator, $dlctIdx + 12)
  $reserved1 = [BitConverter]::ToUInt64($locator, $dlctIdx + 20)
  $reserved2 = [BitConverter]::ToUInt64($locator, $dlctIdx + 28)
  Write-Host "Directory Position: $dirPos"
  Write-Host "Directory Size: $dirSize"
  Write-Host "Reserved1: 0x$($reserved1.ToString('X16'))"
  Write-Host "Reserved2: 0x$($reserved2.ToString('X16'))"
}
else {
  Write-Host "Directory Location: not found" -ForegroundColor Yellow
}
