fn main() {
    println!("cargo:rerun-if-changed=src/Companion.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=src/openvr-sdk");
        cc::Build::new().warnings(false).file("src/openvr-sdk/dashboard.c").compile("rr_dashboard");
        println!("cargo:rerun-if-changed=src/libre");
        let compiler = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap())
            .join(r"Microsoft.NET\Framework64\v4.0.30319\csc.exe");
        let mut cmd = std::process::Command::new(compiler);
        cmd.args([
            "/nologo",
            "/platform:x64",
            "/optimize+",
            r"/reference:src\libre\LibreHardwareMonitorLib.dll",
        ]);
        cmd.arg(format!(
            r"/out:{}\CompanionSensors.exe",
            std::env::var("OUT_DIR").unwrap()
        ));
        for name in [
            "LibreHardwareMonitorLib",
            "System.Memory",
            "System.Buffers",
            "System.Numerics.Vectors",
            "System.Runtime.CompilerServices.Unsafe",
        ] {
            cmd.arg(format!(r"/resource:src\libre\{name}.dll,{name}.dll"));
        }
        assert!(cmd
            .arg(r"src\libre\CpuReader.cs")
            .status()
            .expect("Windows .NET Framework compiler required")
            .success());
        println!("cargo:rerun-if-changed=src/ReleaseReader.cs");
        println!("cargo:rerun-if-changed=src/release-public.xml");
        assert!(std::process::Command::new(
            std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap())
                .join(r"Microsoft.NET\Framework64\v4.0.30319\csc.exe")
        )
        .args([
            "/nologo",
            "/platform:x64",
            "/optimize+",
            "/reference:System.Windows.Forms.dll",
            "/reference:System.IO.Compression.dll",
            "/reference:System.Web.Extensions.dll",
            r"/resource:src\release-public.xml,release.xml"
        ])
        .arg(format!(
            r"/out:{}\ReleaseReader.exe",
            std::env::var("OUT_DIR").unwrap()
        ))
        .arg(r"src\ReleaseReader.cs")
        .status()
        .unwrap()
        .success());
        let mut resource = winresource::WindowsResource::new();
        println!("cargo:rerun-if-changed=src/whats-new.txt");
        resource.set("Comments", include_str!("src/whats-new.txt").trim());
        resource.set_icon("src/Companion.ico");
        resource.set("ProductName", "Refract Companion");
        resource.set("FileDescription", "Refract Companion");
        resource.set("OriginalFilename", "Refract-Companion.exe");
        resource.set("ProductVersion", env!("CARGO_PKG_VERSION"));
        resource.set("FileVersion", concat!(env!("CARGO_PKG_VERSION"), ".0"));
        let parts = [
            env!("CARGO_PKG_VERSION_MAJOR"),
            env!("CARGO_PKG_VERSION_MINOR"),
            env!("CARGO_PKG_VERSION_PATCH"),
        ];
        let numeric = parts.into_iter().fold(0_u64, |v, part| {
            (v << 16) | u64::from(part.parse::<u16>().expect("Windows version component"))
        });
        resource.set_version_info(winresource::VersionInfo::FILEVERSION, numeric << 16);
        resource
            .compile()
            .expect("Windows executable resource compilation failed");
    }
}
