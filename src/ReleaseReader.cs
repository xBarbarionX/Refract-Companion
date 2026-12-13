using System;
using System.Diagnostics;
using System.IO;

using System.Web.Script.Serialization;
using System.Net;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Windows.Forms;

class ReleaseReader {
    const string Raw="https://raw.githubusercontent.com/xBarbarionX/Refract-Companion/main";
    const string Releases="https://github.com/xBarbarionX/Refract-Companion/releases/latest/download";
    const string Api="https://api.github.com/repos/xBarbarionX/Refract-Companion/releases";
    const string Asset="Refract-Companion.exe";
    public class FileAsset { public string name {get;set;} }
    public class Release { public FileAsset[] assets {get;set;} public string tag_name {get;set;} public string body {get;set;} }
    internal static byte[] Proof(string json,out string tag){
        var release=new JavaScriptSerializer().Deserialize<Release>(json);
        tag=release.tag_name;
        int matches=0;
        foreach(var item in release.assets??new FileAsset[0])if(item.name==Asset)matches++;
        if(matches!=1)throw new InvalidDataException("Missing or ambiguous Windows executable");
        const string prefix="<!-- refract-signature ";
        string body=release.body??"";
        int start=body.IndexOf(prefix,StringComparison.Ordinal);
        if(start<0 || start!=body.LastIndexOf(prefix,StringComparison.Ordinal))throw new InvalidDataException();
        start+=prefix.Length;
        int end=body.IndexOf(" -->",start,StringComparison.Ordinal);
        if(end<=start || end-start>4096)throw new InvalidDataException();
        return Encoding.ASCII.GetBytes(body.Substring(start,end-start));
    }
    static bool downloading;
    internal static bool Allowed(Uri u){
        return u.Scheme=="https" && u.IsDefaultPort && u.UserInfo=="" && u.Fragment=="" &&
          (u.Host=="github.com" || u.Host=="release-assets.githubusercontent.com" || u.Host=="objects.githubusercontent.com" || u.Host=="github-releases.githubusercontent.com");
    }
    static string phase="update";
    const int Limit=96*1024*1024;
    internal static Uri Fresh(string root,string name,Uri u){
        // Refresh only the manifest. Keep versioned binaries and signed redirects intact.
        if(name=="latest" && root==Api)
            return new UriBuilder(u){Query="check="+Guid.NewGuid().ToString("N")}.Uri;
        return u;
    }
    internal static Uri Download(string tag){
        return new Uri(new Uri(Releases),"/xBarbarionX/Refract-Companion/releases/download/"+tag+"/"+Asset);
    }
    static byte[] Read(string root,string name,int max) {
        if(Path.IsPathRooted(root)){
            if(!Path.IsPathRooted(Path.GetPathRoot(root)) || Path.GetPathRoot(root).Length<3) throw new IOException();
            using(var f=File.OpenRead(Path.Combine(root,name))) return Limited(f,max,f.Length);
        }
        var u=root==Releases?Download(name):new Uri(root.TrimEnd('/')+"/"+name);
        if(u.Scheme!="https" || u.UserInfo!="" || u.Query!="" || u.Fragment!="") throw new IOException();
        u=Fresh(root,name,u);
        // Legacy csc targets otherwise negotiate only SSL3 and TLS 1.0 on some PCs.
        ServicePointManager.SecurityProtocol=SecurityProtocolType.Tls12;
        for(int hop=0;hop<=5;hop++){
        var r=(HttpWebRequest)WebRequest.Create(u);
        r.AllowAutoRedirect=false;
        r.AutomaticDecompression=DecompressionMethods.GZip | DecompressionMethods.Deflate;
        r.CachePolicy=new System.Net.Cache.RequestCachePolicy(System.Net.Cache.RequestCacheLevel.NoCacheNoStore);
        r.Timeout=15000;
        r.ReadWriteTimeout=15000;
        r.UserAgent="RefractCompanion";
        using(var response=(HttpWebResponse)r.GetResponse()){
            int status=(int)response.StatusCode;
            if((status==301||status==302||status==303||status==307||status==308) && root==Releases){
                var location=response.Headers["Location"];
                if(String.IsNullOrEmpty(location))throw new IOException();
                u=new Uri(u,location);
                if(!Allowed(u))throw new IOException();
                continue;
            }
            if(response.StatusCode!=HttpStatusCode.OK) throw new InvalidDataException("Expected a direct HTTPS file. Check the update address.");
            using(var stream=response.GetResponseStream()) return Limited(stream,max,response.ContentLength);
        }
        }
        throw new IOException();
    }
    static void Progress(long bytes,long total){
        Console.WriteLine("P "+bytes+" "+total);
        Console.Out.Flush();
    }
    static byte[] Limited(Stream input,int max,long total){
        long last=-262144;
        if(total>max)throw new IOException();
        using(var m=new MemoryStream()){
            var buffer=new byte[65536];
            int n;
            while((n=input.Read(buffer,0,buffer.Length))>0){
                if(m.Length+n>max) throw new IOException();
                m.Write(buffer,0,n);
                if(downloading && m.Length-last>=262144){Progress(m.Length,total);last=m.Length;}
            }
            if(downloading)Progress(m.Length,m.Length);
            return m.ToArray();
        }
    }
    static string Hash(byte[] b){
        using(var sha=SHA256.Create()) return Convert.ToBase64String(sha.ComputeHash(b));
    }
    static Version Verify(byte[] manifest,out string hash){
        string[] parts=Encoding.ASCII.GetString(manifest).Trim().Split('|');
        if(parts.Length!=3) throw new InvalidDataException();
        hash=parts[1];
        using(var rsa=new RSACryptoServiceProvider())
        using(var sr=new StreamReader(Assembly.GetExecutingAssembly().GetManifestResourceStream("release.xml"))){
            rsa.PersistKeyInCsp=false;
            rsa.FromXmlString(sr.ReadToEnd());
            if(!rsa.VerifyData(Encoding.ASCII.GetBytes("Refract-x64|"+parts[0]+"|"+hash),"SHA256",Convert.FromBase64String(parts[2]))) throw new CryptographicException();
        }
        return Version.Parse(parts[0]);
    }
    static Version VersionOf(string path){
        var f=FileVersionInfo.GetVersionInfo(path);
        if(f.ProductName!="Refract Companion") throw new InvalidDataException();
        return Version.Parse(f.FileVersion);
    }
    static int Main(string[] a){
        bool announced=false;
        bool apply=a.Length==4 && a[0]=="install";
        string tmp=null;
        try{
            string dir=Path.GetDirectoryName(Assembly.GetExecutingAssembly().Location);
            string meta=Path.Combine(dir,"release.txt"),stage=Path.Combine(dir,"ready.bin");
            string hash;
            if(!apply){
                var source=a[0].TrimEnd('/');
                if(Path.IsPathRooted(a[0]))source=a[0];
                // Older installations persisted the raw folder. Keep that preference usable.
                if(source==Raw)source=Releases;
                bool official=source==Releases;
                phase=official?"GitHub release":"release.txt";
                string tag=null;
                var m=official?Proof(Encoding.UTF8.GetString(Read(Api,"latest",1048576)),out tag):Read(source,"release.txt",4096);
                phase="release signature";
                var v=Verify(m,out hash);
                if(official && (v.Revision!=0 || tag!="v"+v.ToString(3)))throw new InvalidDataException();
                if(v<=Version.Parse(a[1])){
                    Console.WriteLine("Current "+v.ToString(3));
                    return 0;
                }
                phase=official?Asset:"Refract-"+v+".bin";
                downloading=true;
                Progress(0,0);
                var data=Read(source,official?tag:phase,Limit);
                downloading=false;

                phase="download checksum";
                if(Hash(data)!=hash) throw new CryptographicException();
                phase="local update cache";
                File.WriteAllBytes(stage,data);
                phase="download version";
                if(VersionOf(stage)!=v) throw new InvalidDataException();
                phase="local update cache";
                File.WriteAllBytes(meta,m);
                var notes=FileVersionInfo.GetVersionInfo(stage).Comments??"";
                Console.OutputEncoding=new UTF8Encoding(false);
                Console.WriteLine("V "+v.ToString(3));
                Console.WriteLine("N "+notes.Replace("\r"," ").Replace("\n"," "));
                return 0;
            }
            phase="installation";
            var target=Path.GetFullPath(a[1]);
            if(Path.GetExtension(target).ToLowerInvariant()!=".exe") throw new IOException();
            var next=Verify(Read(dir,"release.txt",4096),out hash);
            var bytes=Read(dir,"ready.bin",Limit);
            if(Hash(bytes)!=hash || next.ToString(3)!=a[3] || next<=VersionOf(target)) throw new InvalidDataException();
            tmp=target+"."+Guid.NewGuid().ToString("N")+".tmp";
            using(var f=new FileStream(tmp,FileMode.CreateNew,FileAccess.Write,FileShare.None)) f.Write(bytes,0,bytes.Length);
            if(VersionOf(tmp)!=next) throw new InvalidDataException();

            using(var parent=Process.GetProcessById(int.Parse(a[2]))){
                announced=true; Console.WriteLine("READY");Console.Out.Flush();
                if(!parent.WaitForExit(30000)) throw new IOException();
            }
            string backup=target+"."+VersionOf(target)+"."+Guid.NewGuid().ToString("N").Substring(0,8)+".bak";
            string token=Guid.NewGuid().ToString("N");
            string marker=Path.Combine(dir,"started-"+token);
            File.Replace(tmp,target,backup);
            try{
                using(var child=Process.Start(new ProcessStartInfo(target,"--updated="+token){UseShellExecute=false,WorkingDirectory=Path.GetDirectoryName(target)})){
                    for(int i=0;i<300;i++){
                        if(File.Exists(marker))break;
                        if(child.WaitForExit(100))throw new IOException();
                    }
                    // A slow running process must never be terminated or replaced.
                    if(!File.Exists(marker))return 0;
                }
            }catch{
                File.Replace(backup,target,null);
                Process.Start(new ProcessStartInfo(target,"--recovered"){UseShellExecute=false,WorkingDirectory=Path.GetDirectoryName(target)});
                throw;
            }
            // Only remove files from this transaction after the child acknowledges startup.
            foreach(var path in new[]{backup,marker,stage,meta}){
                for(int attempt=0;attempt<5;attempt++){
                    try{File.Delete(path);break;}
                    catch(IOException){}
                    catch(UnauthorizedAccessException){}
                    System.Threading.Thread.Sleep(200);
                }
            }
            return 0;
        }catch(Exception e){
            var w=e as WebException;
            string reason="Could not read "+phase+".";
            if(w!=null){
                var response=w.Response as HttpWebResponse;
                if(response!=null)reason="Server returned HTTP "+(int)response.StatusCode+" for "+phase+". Check the published files.";
                else switch(w.Status){
                    case WebExceptionStatus.NameResolutionFailure:reason="Cannot find the update server. Check the address and internet connection.";break;
                    case WebExceptionStatus.TrustFailure:reason="Windows could not verify the server certificate. Check the system clock.";break;
                    case WebExceptionStatus.SecureChannelFailure:reason="Secure connection failed. The server must support TLS 1.2.";break;
                    case WebExceptionStatus.Timeout:reason="Update server timed out. Try again later.";break;
                    default:reason="Connection failed while fetching "+phase+" ("+w.Status+").";break;
                }
            }else if(e is UnauthorizedAccessException)reason="Windows denied access during "+phase+".";
            else if(e is CryptographicException || phase=="release signature" || phase=="download version")reason="Invalid "+phase+". Only use an original signed release.";
            else if(e is FileNotFoundException || e is DirectoryNotFoundException)reason="Missing "+phase+". Check the release folder.";
            else if(phase=="local update cache" || phase=="installation")reason="Could not prepare "+phase+". Check free space and write access.";
            Console.Error.WriteLine(reason);
            if(announced) MessageBox.Show("The new version could not start. Check Companion and the previous backup in the app folder.","Refract Companion");
            return 1;
        }finally{if(tmp!=null && File.Exists(tmp))File.Delete(tmp);}
    }
}
