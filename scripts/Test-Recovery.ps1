$ErrorActionPreference='Stop'
$csc="$env:windir/Microsoft.NET/Framework64/v4.0.30319/csc.exe"
$dir=(New-Item -ItemType Directory -Path "rollback-$([guid]::NewGuid())").FullName
$rsa=[Security.Cryptography.RSA]::Create(2048)
try{
$rsa.ToXmlString($false)|Set-Content "$dir/test.xml"
(Get-Content src/ReleaseReader.cs -Raw).Replace('MessageBox.Show(','Console.Error.WriteLine(')|Set-Content "$dir/Reader.cs"
Push-Location $dir
try{
& $csc /nologo /reference:System.Windows.Forms.dll /reference:System.IO.Compression.dll /reference:System.Web.Extensions.dll /resource:test.xml,release.xml /out:Reader.exe Reader.cs
foreach($v in 1,2){
@"
using System.Reflection;
[assembly:AssemblyProduct("Refract Companion")]
[assembly:AssemblyFileVersion("1.0.$v.0")]
class Fixture { static void Main(string[] a){if ($v==1 && a.Length>0)System.IO.File.WriteAllText("restored.txt",a[0]);} }
"@ |Set-Content Fixture.cs
& $csc /nologo "/out:App$v.exe" Fixture.cs
}
Copy-Item App1.exe Target.exe
Copy-Item App2.exe ready.bin
$b=[IO.File]::ReadAllBytes("$dir/ready.bin")
$hash=[Convert]::ToBase64String([Security.Cryptography.SHA256]::HashData($b))
$sig=[Convert]::ToBase64String($rsa.SignData([Text.Encoding]::ASCII.GetBytes("Refract-x64|1.0.2.0|$hash"),[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1))
"1.0.2.0|$hash|$sig" |Set-Content release.txt -Encoding ascii
$parent=Start-Process powershell.exe -ArgumentList '-NoProfile -Command Start-Sleep -Seconds 2' -WindowStyle Hidden -PassThru
./Reader.exe install "$dir/Target.exe" $parent.Id 1.0.2 2>fixture.log
if($LASTEXITCODE -ne 1){throw 'Expected failed launch status'}
for($i=0;$i -lt 50 -and !(Test-Path restored.txt);$i++){Start-Sleep -Milliseconds 100}
if((Get-FileHash Target.exe).Hash -ne (Get-FileHash App1.exe).Hash -or (Get-Content restored.txt) -ne '--recovered'){throw "restore failed"}
"Recovery passed"
# The failed startup is intentional. Report the fixture assertions to CI.
$global:LASTEXITCODE=0
}finally{Pop-Location}
}finally{$rsa.Dispose()}
