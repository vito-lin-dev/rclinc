# Imports the certificate in WINDOWS_CERTIFICATE and prints its thumbprint. For
# scripts/package-gui.sh, following https://v2.tauri.app/distribute/sign/windows/.
$ErrorActionPreference = 'Stop'
$folder = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid()))
try {
    $text = Join-Path $folder 'certificate.txt'
    $file = Join-Path $folder 'certificate.pfx'
    Set-Content -Path $text -Value $env:WINDOWS_CERTIFICATE
    certutil -decode $text $file | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'WINDOWS_CERTIFICATE is not a certificate in base64' }
    $password = ConvertTo-SecureString -String $env:WINDOWS_CERTIFICATE_PASSWORD -Force -AsPlainText
    $certificate = Import-PfxCertificate -FilePath $file -Password $password `
        -CertStoreLocation Cert:\CurrentUser\My
    $certificate.Thumbprint
} finally {
    Remove-Item -Recurse -Force $folder
}
