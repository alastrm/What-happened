# Engineering source map

The initial implementation plan was designed against official references below. Consult the current documentation and installed Rust crate signatures as you implement; links are not a substitute for target tests. M1 compiled against windows 0.62.2 with Win32_System_EventLog, Win32_System_Threading and Win32_Security. See the lockfile and TESTING.md.

## Tauri 2
- [Tauri browser arguments](https://v2.tauri.app/reference/config/#additionalbrowserargs) and [window builder](https://docs.rs/tauri/latest/tauri/webview/struct.WebviewWindowBuilder.html). Check the locked Wry implementation when updating.
- [WebView2 data and privacy](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/data-privacy) and [browser flag limitations](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/webview-features-flags). Browser flags are unsuitable as production network controls.
- [WebView2 memory usage levels](https://learn.microsoft.com/en-us/dotnet/api/microsoft.web.webview2.core.corewebview2memoryusagetargetlevel) and [ICoreWebView2_19](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_19). The memory target is a hint and may affect reactivation latency.
- Prerequisites (Windows C++ build tools / WebView2): https://v2.tauri.app/start/prerequisites/
- Rust commands and JavaScript invocation: https://v2.tauri.app/develop/calling-rust/
- WebView runtime information: https://v2.tauri.app/reference/webview-versions/
- Single instance plugin (M2): https://v2.tauri.app/plugin/single-instance/
- Tray reference (M2): https://v2.tauri.app/reference/javascript/api/namespacetray/

## Microsoft Windows Event Log
- API overview and functions: https://learn.microsoft.com/en-us/windows/win32/wes/windows-event-log-functions
- Subscribing, pull/push and start positions: https://learn.microsoft.com/en-us/windows/win32/wes/subscribing-to-events
- EvtSubscribe API: https://learn.microsoft.com/en-us/windows/win32/api/winevt/nf-winevt-evtsubscribe
- EvtCreateBookmark (persistence/resume): https://learn.microsoft.com/en-us/windows/win32/api/winevt/nf-winevt-evtcreatebookmark
- EvtQuery (alternative recent-history query): https://learn.microsoft.com/en-us/windows/win32/api/winevt/nf-winevt-evtquery
- Strict bookmark flags [EVT_SUBSCRIBE_FLAGS](https://learn.microsoft.com/en-us/windows/win32/api/winevt/ne-winevt-evt_subscribe_flags)
- Pull enumeration [EvtNext](https://learn.microsoft.com/en-us/windows/win32/api/winevt/nf-winevt-evtnext)
- Bounded buffers [EvtRender](https://learn.microsoft.com/en-us/windows/win32/api/winevt/nf-winevt-evtrender)
- winevt.h API index: https://learn.microsoft.com/en-us/windows/win32/api/winevt/

## M2 collectors
- [Configuration Manager callbacks](https://learn.microsoft.com/en-us/windows/win32/api/cfgmgr32/nf-cfgmgr32-cm_register_notification) and [USB device interface](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/guid-devinterface-usb-device).
- [IMMNotificationClient](https://learn.microsoft.com/en-us/windows/win32/api/mmdeviceapi/nn-mmdeviceapi-immnotificationclient) and [endpoint registration](https://learn.microsoft.com/en-us/windows/win32/api/mmdeviceapi/nf-mmdeviceapi-immdeviceenumerator-registerendpointnotificationcallback).
- [Tauri tray](https://v2.tauri.app/learn/system-tray/), [autostart](https://v2.tauri.app/plugin/autostart/), and [single instance](https://v2.tauri.app/plugin/single-instance/).

## Later collectors
- CM_Register_Notification (PnP notification): https://learn.microsoft.com/en-us/windows/win32/api/cfgmgr32/nf-cfgmgr32-cm_register_notification
- For audio, network, ETW, performance counters: verify official Microsoft Learn APIs and permission requirements in their respective milestone before choosing implementation. No promise that every source is accessible to a standard user.
