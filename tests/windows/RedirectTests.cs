using System;
class Tests {
 static void Main(){
  foreach(string good in new string[]{"https://github.com/owner/repo/releases/download/v/file","https://release-assets.githubusercontent.com/path?sig=abc","https://objects.githubusercontent.com/file"})if(!ReleaseReader.Allowed(new Uri(good)))throw new Exception(good);
  foreach(string bad in new string[]{"https://github.com.evil.invalid/file","http://github.com/file","https://github.com:8000/","https://example.com@github.com/","https://other.invalid/file"})if(ReleaseReader.Allowed(new Uri(bad)))throw new Exception(bad);
  string root="https://github.com/xBarbarionX/Refract-Companion/releases/latest/download";
  Uri original=new Uri(root+"/latest");
  if(ReleaseReader.Fresh("https://api.github.com/repos/xBarbarionX/Refract-Companion/releases","latest",original)==ReleaseReader.Fresh("https://api.github.com/repos/xBarbarionX/Refract-Companion/releases","latest",original))throw new Exception("cached");
  if(ReleaseReader.Fresh(root,"app.bin",original)!=original || ReleaseReader.Fresh("https://example.org","release.txt",original)!=original)throw new Exception("custom");
  if(ReleaseReader.Download("v2.1.34").AbsoluteUri!="https://github.com/xBarbarionX/Refract-Companion/releases/download/v2.1.34/Refract-Companion.exe")throw new Exception("tagged ZIP URL");
  string tag;
  string asset="{\"name\":\"Refract-Companion.exe\"}";
  foreach(string invalid in new[]{"",asset+","+asset,"{\"name\":\"wrong.exe\"}"}){
   try{ReleaseReader.Proof("{\"assets\":["+invalid+"],\"body\":\"<!-- refract-signature x -->\"}",out tag);throw new Exception("asset selection");}
   catch(System.IO.InvalidDataException){}
  }
  Console.WriteLine("Redirect and cache cases passed");
 }
}
