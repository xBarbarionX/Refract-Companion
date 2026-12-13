param([Parameter(Mandatory)][string]$Exe,[Parameter(Mandatory)][string]$Key,[Parameter(Mandatory)][string]$Output)
$ErrorActionPreference='Stop'
$exePath=(Resolve-Path $Exe).Path
$f=[Diagnostics.FileVersionInfo]::GetVersionInfo($exePath)
if($f.ProductName -ne 'Refract Companion'){throw 'Unexpected application'}
$v=([version]$f.FileVersion).ToString()
$rsa=[Security.Cryptography.RSA]::Create()
$plain=[Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes((Resolve-Path $Key).Path),$null,'CurrentUser')
try{
 $n=0
 $rsa.ImportRSAPrivateKey($plain,[ref]$n)
 if($rsa.ToXmlString($false) -cne (Get-Content "$PSScriptRoot/src/release-public.xml" -Raw).Trim()){throw 'Incorrect signing key'}
 $bytes=[IO.File]::ReadAllBytes($exePath)
 $hash=[Convert]::ToBase64String([Security.Cryptography.SHA256]::HashData($bytes))
 $sig=[Convert]::ToBase64String($rsa.SignData([Text.Encoding]::ASCII.GetBytes("Refract-x64|$v|$hash"),[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1))
 $dir=(New-Item -ItemType Directory -Path $Output -Force).FullName
 [IO.File]::WriteAllBytes("$dir/Refract-Companion.exe",$bytes)
 if($v -eq '2.1.35.0'){
 $zip=[IO.Compression.ZipFile]::Open("$dir/Refract-Companion-x64.zip",'Create')
 try {
  $entry=$zip.CreateEntry('Refract Companion.exe')
  $stream=$entry.Open()
  try { $stream.Write($bytes,0,$bytes.Length) } finally { $stream.Dispose() }
 } finally { $zip.Dispose() }
 }
 [IO.File]::WriteAllText("$dir/signature","$v|$hash|$sig")
}finally{$rsa.Dispose();[array]::Clear($plain,0,$plain.Length)}
