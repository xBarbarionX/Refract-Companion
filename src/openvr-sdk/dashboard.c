#include <windows.h>
#include <tlhelp32.h>
#undef EXTERN_C
#include "openvr_capi.h"
#define TABLE ((struct VR_IVROverlay_FnTable*)api)
int rr_server(void) {
  PROCESSENTRY32W e={0}; e.dwSize=sizeof(e); int found=0;
  HANDLE s=CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0);
  if(s==INVALID_HANDLE_VALUE) return 0;
  for(BOOL more=Process32FirstW(s,&e);more;more=Process32NextW(s,&e)) {
    if(lstrcmpiW(e.szExeFile,L"vrserver.exe")==0){found=1;break;}
  }
  CloseHandle(s); return found;
}
// Keep a handle to this exact server so a quick restart cannot mask its exit.
void* rr_server_process(void) {
  DWORD session;
  if(!ProcessIdToSessionId(GetCurrentProcessId(),&session)) return NULL;
  PROCESSENTRY32W entry={0}; entry.dwSize=sizeof(entry);
  HANDLE snapshot=CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0);
  if(snapshot==INVALID_HANDLE_VALUE) return NULL;
  HANDLE server=NULL;
  for(BOOL more=Process32FirstW(snapshot,&entry);more;more=Process32NextW(snapshot,&entry)) {
    DWORD other;
    if(lstrcmpiW(entry.szExeFile,L"vrserver.exe")!=0 ||
       !ProcessIdToSessionId(entry.th32ProcessID,&other) || other!=session) continue;
    server=OpenProcess(SYNCHRONIZE,FALSE,entry.th32ProcessID);
    if(server) break;
  }
  CloseHandle(snapshot);
  return server;
}
int rr_server_exited(void* server) { return WaitForSingleObject(server,0)==WAIT_OBJECT_0; }
void rr_server_release(void* server) { CloseHandle(server); }
int rr_create(void* api,uint64_t* main,uint64_t* icon) {
  int r=TABLE->CreateDashboardOverlay("org.xbarbarionx.refractcompanion.dashboard","Refract Companion",main,icon);
  if(r) return r;
  HmdVector2_t mouse={{960,700}};
  if((r=TABLE->SetOverlayWidthInMeters(*main,1.65f))) return r;
  if((r=TABLE->SetOverlayInputMethod(*main,VROverlayInputMethod_Mouse))) return r;
  TABLE->SetOverlayFlag(*main,VROverlayFlags_SendVRSmoothScrollEvents,1);
  TABLE->SetOverlayFlag(*main,VROverlayFlags_EnableClickStabilization,1);
  TABLE->SetOverlayFlag(*main,VROverlayFlags_EnableControlBar,1);
  TABLE->SetOverlayFlag(*main,VROverlayFlags_EnableControlBarKeyboard,1);
  return TABLE->SetOverlayMouseScale(*main,&mouse);
}
void rr_destroy(void* api,uint64_t main,uint64_t icon){
  if(icon) TABLE->DestroyOverlay(icon);
  if(main) TABLE->DestroyOverlay(main);
}
int rr_raw(void* api,uint64_t h,void* rgba,uint32_t w,uint32_t height){
  return TABLE->SetOverlayRaw(h,rgba,w,height,4);
}
int rr_active(void* api,uint64_t main) {
  uint32_t flags;
  if(TABLE->GetOverlayFlags(main,&flags)) return -1;
  return TABLE->IsDashboardVisible() && TABLE->IsActiveDashboardOverlay(main);
}
int rr_event(void* api,uint64_t main,float* x,float* y,char* text) {
  struct VREvent_t event={0};
  if(!TABLE->PollNextOverlayEvent(main,&event,sizeof(event))) return 0;
  switch(event.eventType) {
    case EVREventType_VREvent_Quit: return -1;
    case EVREventType_VREvent_MouseMove:
    case EVREventType_VREvent_MouseButtonDown:
    case EVREventType_VREvent_MouseButtonUp:
      *x=event.data.mouse.x; *y=event.data.mouse.y; // Windows overlay mouse coordinates are top-down.
      if(event.eventType==EVREventType_VREvent_MouseMove) return 2;
      if(event.data.mouse.button!=EVRMouseButton_VRMouseButton_Left) return 1;
      return event.eventType==EVREventType_VREvent_MouseButtonDown ? 3 : 4;
    case EVREventType_VREvent_MouseLeave: return 5;
    case EVREventType_VREvent_ScrollSmooth:
    case EVREventType_VREvent_ScrollDiscrete:
      *x=event.data.scroll.xdelta; *y=event.data.scroll.ydelta; return 6;
    case EVREventType_VREvent_KeyboardCharInput:
      memcpy(text,event.data.keyboard.cNewInput,8); return 7;
    default: return 1;
  }
}
int rr_texture(void* api,uint64_t h,uint32_t id) {
  struct Texture_t texture={(void*)(uintptr_t)id,ETextureType_TextureType_OpenGL,EColorSpace_ColorSpace_Auto};
  return TABLE->SetOverlayTexture(h,&texture);
}
int rr_width(void* api,uint64_t h,float width) { return TABLE->SetOverlayWidthInMeters(h,width); }
int rr_dashboard_open(void* api) { return TABLE->IsDashboardVisible(); }
int rr_visible(void* api,uint64_t h) { return TABLE->IsOverlayVisible(h); }
int rr_splash_create(void* api,uint64_t* h) {
  int r=TABLE->CreateOverlay("org.xbarbarionx.refractcompanion.launch","Refract Companion launch",h);
  if(r) return r;
  if((r=TABLE->SetOverlayWidthInMeters(*h,1.04f))) return r;
  if((r=TABLE->SetOverlayInputMethod(*h,VROverlayInputMethod_None))) return r;
  struct HmdMatrix34_t transform={{{1,0,0,0},{0,1,0,0.14f},{0,0,1,-1.45f}}};
  // Tracked-device index zero is the headset, not a room anchor.
  if((r=TABLE->SetOverlayTransformTrackedDeviceRelative(*h,0,&transform))) return r;
  return TABLE->SetOverlayFlag(*h,VROverlayFlags_IsPremultiplied,1);
}
int rr_splash_alpha(void* api,uint64_t h,float alpha) { return TABLE->SetOverlayAlpha(h,alpha); }
int rr_splash_show(void* api,uint64_t h) { return TABLE->ShowOverlay(h); }
void rr_splash_hide(void* api,uint64_t h) {
  if(h) { TABLE->HideOverlay(h); TABLE->DestroyOverlay(h); }
}


#define APPS ((struct VR_IVRApplications_FnTable*)api)
int rr_startup_status(void* api,const char* key) {
  if(!APPS->IsApplicationInstalled((char*)key)) return 0;
  return APPS->GetApplicationAutoLaunch((char*)key) ? 2 : 1;
}
int rr_startup_manifest(void* api,const char* path) {
  return APPS->AddApplicationManifest((char*)path,0);
}
int rr_startup_toggle(void* api,const char* key,int enabled) {
  return APPS->SetApplicationAutoLaunch((char*)key,enabled != 0);
}
int rr_startup_binary(void* api,const char* key,char* output,uint32_t capacity) {
  EVRApplicationError err=EVRApplicationError_VRApplicationError_None;
  uint32_t size=APPS->GetApplicationPropertyString((char*)key,
       EVRApplicationProperty_VRApplicationProperty_BinaryPath_String,output,capacity,&err);
  return err==EVRApplicationError_VRApplicationError_None && size>0 && size<=capacity;
}


int rr_intro_tracking(void* api) {
  if(!api) return -1;
  struct VR_IVRSystem_FnTable* sys=(struct VR_IVRSystem_FnTable*)api;
  struct TrackedDevicePose_t pose={0};
  sys->GetDeviceToAbsoluteTrackingPose(ETrackingUniverseOrigin_TrackingUniverseStanding,0,&pose,1);
  if(!pose.bPoseIsValid || !pose.bDeviceIsConnected) return 0;
  EDeviceActivityLevel activity=sys->GetTrackedDeviceActivityLevel(0);
  return (activity==EDeviceActivityLevel_k_EDeviceActivityLevel_UserInteraction ||
          activity==EDeviceActivityLevel_k_EDeviceActivityLevel_UserInteraction_Timeout) ? 2 : 1;
}
