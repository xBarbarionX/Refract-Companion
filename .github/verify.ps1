$ErrorActionPreference = 'Stop'
$version, $digest, $signature = (Get-Content signature -Raw).Trim().Split('|')
if ($version -notmatch '^\d+\.\d+\.\d+\.0$') { throw 'Invalid version' }
$rsa = [Security.Cryptography.RSA]::Create()
try {
    $rsa.FromXmlString((Get-Content key.xml -Raw))
    $payload = [Text.Encoding]::ASCII.GetBytes("Refract-x64|$version|$digest")
    if (!$rsa.VerifyData($payload, [Convert]::FromBase64String($signature), [Security.Cryptography.HashAlgorithmName]::SHA256, [Security.Cryptography.RSASignaturePadding]::Pkcs1)) { throw 'Signature mismatch' }
    $bytes = [IO.File]::ReadAllBytes((Resolve-Path 'Refract-Companion.exe').Path)
    if ([Convert]::ToBase64String([Security.Cryptography.SHA256]::HashData($bytes)) -cne $digest) { throw 'Checksum mismatch' }
    Write-Host "Verified signed release $version"
} finally { $rsa.Dispose() }
