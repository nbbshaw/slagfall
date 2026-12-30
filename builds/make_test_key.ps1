# Make the lasting key for Android test builds, on Windows. See "Android test key" in builds/README.md.
# It is not the key for public releases. Keep the file, and never paste its contents into a chat.
$ErrorActionPreference = "Stop"

$folder = Join-Path ([Environment]::GetFolderPath("MyDocuments")) "Slagfall test key"
$file = Join-Path $folder "slagfall-test-key.pfx"
if (Test-Path $file) { throw "There is already a key at $file. Use that one." }
New-Item -ItemType Directory -Force $folder | Out-Null

$rsa = New-Object System.Security.Cryptography.RSACng 3072
$request = New-Object System.Security.Cryptography.X509Certificates.CertificateRequest(
    "CN=Slagfall test builds", $rsa,
    [System.Security.Cryptography.HashAlgorithmName]::SHA256,
    [System.Security.Cryptography.RSASignaturePadding]::Pkcs1)
$now = [DateTimeOffset]::UtcNow
$certificate = $request.CreateSelfSigned($now.AddDays(-1), $now.AddYears(30))
$bytes = $certificate.Export([System.Security.Cryptography.X509Certificates.X509ContentType]::Pfx, "slagfall-test")
[IO.File]::WriteAllBytes($file, $bytes)

Set-Clipboard ([Convert]::ToBase64String($bytes))
Write-Host "Saved $file. Keep a copy of it somewhere safe."
Write-Host "The secret for GitHub is now on the clipboard."
