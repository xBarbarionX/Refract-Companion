"""Fail closed without logging matched content or local paths."""
from pathlib import Path
import hashlib, re, subprocess, sys, zipfile, io
def check(data,label,binary=False):
    rules = [rb"-----BEGIN (?:[A-Z ]+ )?PRIVATE KEY",rb"gh[pousr]_[A-Za-z0-9]{35}",rb"github_pat_[\w]{40}",rb"AKIA[A-Z0-9]{16}",rb"<D>[\w+/=]{90}",rb"(?i)(?:password|api[_-]?key|secret|access_token)\s*[:=]\s*[\x22\x27]?[\w/+=.-]{14,}",rb"(?i)[a-z]:[\\/]+users[\\/]+(?!public|default)[^\\/\x00\s]{2,}"]
    if binary:
        # Upstream CI symbol records, checked exactly. Never exempt a developer profile.
        for record in [b'D:\\a\\LibreHardwareMonitor\\LibreHardwareMonitor\\LibreHardwareMonitorLib\\obj\\x64\\Release\\net472\\LibreHardwareMonitorLib.pdb', b'D:\\a\\_work\\1\\s\\artifacts\\obj\\System.Runtime.CompilerServices.Unsafe\\Release\\net462\\System.Runtime.CompilerServices.Unsafe.pdb']:
            data=data.replace(record,b'upstream')
        rules.append(rb"(?i)build[\\/]+documents[\\/]")
        rules += [rb"(?i)[a-z]:[\\/][a-z0-9_. -]+[\\/][^\0\r\n]{1,300}\.(?:rs|pdb|cs)\b",rb"(?i)/home/[^/]+/\.cargo/"]
    for rule in rules:
        if any(re.search(rule,b) for b in (data,data.replace(b'\0',b''))):
            raise SystemExit("Privacy check failed in "+label+" rule "+str(rules.index(rule)))
def source(names,read):
    for name in names:
        if re.search(r"(?i)(?:^|/)(?:target/|\.env(?:\.|$)|private-audit|signature$|release\.txt$|(?:visible|hidden)\.csv$|notifications\.(?:json|writing)$|History-[^/]*\.json$|report\.json$)|\.(?:dpapi|pfx|pem|key|bak|bin|exe|zip|log|tmp|bundle|pdb)$", name):
            raise SystemExit("Unexpected tracked file type")
        data=read(name)
        if name=="vendor/eframe/src/native/file_storage.rs":
            data=data.replace(b"C:"+rb"\Users\UserName\AppData",b"example")
        check(data,name)
if __name__=="__main__":
    if len(sys.argv)==1:
        files=subprocess.check_output(["git","ls-files","-z"]).decode().split("\0")[:-1]
        source(files,lambda n:subprocess.check_output(["git","show",":"+n]))
    for arg in sys.argv[1:]:
        data=Path(arg).read_bytes()
        if arg.endswith(".zip"):
            check(data,"ZIP")
            with zipfile.ZipFile(io.BytesIO(data)) as z:
                if z.namelist()!=["Refract Companion.exe"] or z.infolist()[0].file_size>96*1024**2:raise SystemExit("Unexpected archive")
                data=z.read(z.namelist()[0])
        check(data,"app",True)
        print("Verified executable SHA256",hashlib.sha256(data).hexdigest())
    print("Privacy checks passed")

