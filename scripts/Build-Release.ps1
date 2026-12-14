$ErrorActionPreference='Stop'
$paths=@($env:USERPROFILE,$env:CARGO_HOME,$env:RUSTUP_HOME,(rustc --print sysroot),$PWD.Path) | Where-Object { $_ } | Select-Object -Unique
$flags=@('-Clink-arg=/Brepro')
foreach($path in $paths){
  $flags+="--remap-path-prefix=$path=build"
  $flags+="--remap-path-prefix=$($path.Replace('\','/'))=build"
}
$env:CARGO_ENCODED_RUSTFLAGS=$flags -join [char]31
$env:CARGO_INCREMENTAL='0'
$env:SOURCE_DATE_EPOCH='1797120000'
cargo build --locked --release
if($LASTEXITCODE){throw 'Build failed'}
