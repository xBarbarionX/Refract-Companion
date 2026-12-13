using System;
using System.IO;
using System.IO.MemoryMappedFiles;
using System.Diagnostics;
using System.Security.AccessControl;
using System.ComponentModel;
using System.Text;

using System.Runtime.InteropServices;
using System.Security.Principal;
using Microsoft.Win32;
using System.Reflection;
using System.Globalization;
using System.Threading;
using LibreHardwareMonitor.Hardware;

[assembly: AssemblyTitle("Refract Companion CPU reader")]
[assembly: AssemblyProduct("Refract Companion")]
class CpuReader {
    [DllImport("cfgmgr32.dll",CharSet=CharSet.Unicode)]
    static extern int CM_Locate_DevNodeW(out uint id,string name,uint flags);
    [DllImport("cfgmgr32.dll")]
    static extern int CM_Get_DevNode_Status(out uint status,out uint problem,uint id,uint flags);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern Microsoft.Win32.SafeHandles.SafeFileHandle CreateFileW(string path,uint access,uint share,IntPtr security,uint creation,uint flags,IntPtr template);
    static string CheckDriver() {
        string result="Admin "+(new WindowsPrincipal(WindowsIdentity.GetCurrent()).IsInRole(WindowsBuiltInRole.Administrator)?"yes":"no");
        try {
            string key=@"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\PawnIO";
            string version=Registry.GetValue(@"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO","DisplayVersion",null) as string;
            string instance=Registry.GetValue(key+@"\Enum","0",null) as string;
            result+=" | PawnIO "+(version??"version unknown");
            uint id,status,problem;
            if(instance!=null && CM_Locate_DevNodeW(out id,instance,0)==0 && CM_Get_DevNode_Status(out status,out problem,id,0)==0)
                result+=((status&8)!=0?" started":" stopped")+" (problem "+problem+")";
            else result+=" device unconfirmed";
            // Open and immediately close the documented device. No module or command is sent.
            using(var handle=CreateFileW(@"\\?\GLOBALROOT\Device\PawnIO",0xC0000000,3,IntPtr.Zero,3,0,IntPtr.Zero)) {
                int code=Marshal.GetLastWin32Error();
                if(!handle.IsInvalid) return result+" | Access OK";
                return result+" | "+(code==5?"Access denied":code==2?"Device missing":"Open failed")+" ("+code+")";
            }
        } catch(Exception e){return result+" | "+e.GetType().Name;}
    }
    static Assembly Resolve(object sender, ResolveEventArgs args) {
        var name = new AssemblyName(args.Name).Name + ".dll";
        using (var stream = Assembly.GetExecutingAssembly().GetManifestResourceStream(name)) {
            if (stream == null) return null;
            using (var buffer = new MemoryStream()) {
                stream.CopyTo(buffer);
                return Assembly.Load(buffer.ToArray());
            }
        }
    }
    // The session-local mapping only transports a fixed read request and a bounded response.
    // No paths or arbitrary commands cross this boundary.
    class Channel : IDisposable {
        public MemoryMappedFile Map;
        public MemoryMappedViewAccessor Data;
        public EventWaitHandle Request, Reply;
        public Channel(string token,bool create,bool elevate=false) {
            string name=@"Local\RefractCpu-"+token;
            if(create) {
                var security=new MemoryMappedFileSecurity();
                var events=new EventWaitHandleSecurity();
                security.SetAccessRuleProtection(true,false);
                events.SetAccessRuleProtection(true,false);
                foreach(var sid in new[]{WindowsIdentity.GetCurrent().User,new SecurityIdentifier(WellKnownSidType.BuiltinAdministratorsSid,null)}){
                    security.AddAccessRule(new AccessRule<MemoryMappedFileRights>(sid,MemoryMappedFileRights.FullControl,AccessControlType.Allow));
                    events.AddAccessRule(new EventWaitHandleAccessRule(sid,EventWaitHandleRights.FullControl,AccessControlType.Allow));
                }
                Map=MemoryMappedFile.CreateNew(name,4096,MemoryMappedFileAccess.ReadWrite,MemoryMappedFileOptions.None,elevate?security:null,HandleInheritability.None);
                bool fresh;
                Request=new EventWaitHandle(false,EventResetMode.AutoReset,name+"-request",out fresh,elevate?events:null);
                if(!fresh)throw new IOException();
                Reply=new EventWaitHandle(false,EventResetMode.AutoReset,name+"-reply",out fresh,elevate?events:null);
                if(!fresh)throw new IOException();
            } else {
                Map=MemoryMappedFile.OpenExisting(name,MemoryMappedFileRights.ReadWrite);
                Request=EventWaitHandle.OpenExisting(name+"-request");
                Reply=EventWaitHandle.OpenExisting(name+"-reply");
            }
            Data=Map.CreateViewAccessor(0,4096);
        }
        public void Send(string line){
            var bytes=Encoding.ASCII.GetBytes(line);
            if(bytes.Length>4000)throw new IOException();
            Data.WriteArray(16,bytes,0,bytes.Length);
            Data.Write(8,bytes.Length);
            Reply.Set();
        }
        public string Receive(Process child){
            for(int i=0;!Reply.WaitOne(200);i++){
                if(child.HasExited)throw new IOException();
                if(i>=39)throw new TimeoutException();
            }
            if(Data.ReadInt32(4)!=child.Id)throw new UnauthorizedAccessException();
            int len=Data.ReadInt32(8);
            if(len<=0||len>4000)throw new IOException();
            var bytes=new byte[len];
            Data.ReadArray(16,bytes,0,len);
            return Encoding.ASCII.GetString(bytes);
        }
        public void Dispose(){Data.Dispose();Request.Dispose();Reply.Dispose();Map.Dispose();}
    }
    static void Bridge(bool elevate) {
        string token=Guid.NewGuid().ToString("N");
        using(var channel=new Channel(token,true,elevate)){
            channel.Data.Write(0,Process.GetCurrentProcess().Id);
            var info=new ProcessStartInfo(Assembly.GetExecutingAssembly().Location,"--cpu "+token);
            info.UseShellExecute=elevate;
            info.WindowStyle=ProcessWindowStyle.Hidden;
            info.CreateNoWindow=true;
            if(elevate) info.Verb="runas";
            using(var child=Process.Start(info)){
                try{
                    var hello=channel.Receive(child);
                    if(!hello.StartsWith(elevate?"driver Admin yes":"driver Admin "))throw new UnauthorizedAccessException();
                    Console.WriteLine(hello);
                    while(Console.ReadLine()=="read"){
                        channel.Request.Set();
                        Console.WriteLine(channel.Receive(child));
                    }
                }finally{
                    channel.Data.Write(0,0);
                    channel.Request.Set();
                    child.WaitForExit(500);
                }
            }
        }
    }
    static void Main(string[] args) {
        AppDomain.CurrentDomain.AssemblyResolve += Resolve;
        Thread.CurrentThread.CurrentCulture = CultureInfo.InvariantCulture;
        try {
            if(args.Length==1 && (args[0]=="--request" || args[0]=="--bridge-test")){
                Bridge(args[0]=="--request"); return;
            }
            if(args.Length==2 && args[0]=="--cpu"){
                Guid token;
                if(!Guid.TryParseExact(args[1],"N",out token))return;
                using(var channel=new Channel(token.ToString("N"),false)){
                    channel.Data.Write(4,Process.GetCurrentProcess().Id);
                    channel.Send("driver "+CheckDriver());
                    Run(channel);
                }
                return;
            }
            if(args.Length!=0)return;
            Console.WriteLine("driver "+CheckDriver());
            Run(null);
        } catch(Win32Exception e) {Console.WriteLine(e.NativeErrorCode==1223?"cancelled":"error Windows "+e.NativeErrorCode);}
        catch(Exception e) {Console.WriteLine("error "+e.GetType().Name);}
    }
    [System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
    static void Run(Channel channel) {
        var pc = new Computer { IsCpuEnabled = true };
        try {
            pc.Open();
            while (channel==null ? Console.ReadLine()=="read" : channel.Request.WaitOne(15000) && channel.Data.ReadInt32(0)>0) {
                float temp=0, watts=0;
                int rank=0;
                string thermal="missing",power="missing";
                foreach(var hw in pc.Hardware) {
                    if(hw.HardwareType != HardwareType.Cpu) continue;
                    hw.Update();
                    foreach(var s in hw.Sensors) {
                        float v=s.Value.GetValueOrDefault();
                        if(s.SensorType==SensorType.Temperature) {
                            int priority = s.Name=="Core (Tctl/Tdie)" || s.Name=="CPU Package" ? 3 :
                                s.Name=="Core (Tdie)" ? 2 : s.Name=="Core (Tctl)" ? 1 : 0;
                            if(priority>rank){
                                thermal=s.Name+" "+(s.Value.HasValue?v.ToString("0.0"):"null");
                                if(v>0 && v<=130){temp=v;rank=priority;}
                            }
                        }
                        if(s.SensorType==SensorType.Power &&
                           (s.Name=="Package" || s.Name=="CPU Package")) {
                            power=s.Name+" "+(s.Value.HasValue?v.ToString("0.0"):"null");
                            if(v>0 && v<=1000) watts=v;
                        }
                    }
                    break;
                }
                var line="cpu "+temp+" "+watts+"|"+thermal+" C / "+power+" W";
                if(channel==null)Console.WriteLine(line);else channel.Send(line);
            }
        } finally { pc.Close(); }
    }
}
