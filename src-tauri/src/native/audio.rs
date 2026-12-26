use super::{AUDIO_LOSS, Change, Sink, utf16};
use windows::{
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Foundation::PROPERTYKEY,
        Media::Audio::{
            eCapture as CAPTURE, eCommunications as COMMUNICATIONS, eConsole as CONSOLE,
            eMultimedia as MULTIMEDIA, eRender as RENDER, *,
        },
        System::Com::{
            StructuredStorage::{PropVariantClear, PropVariantToString},
            *,
        },
    },
    core::{HSTRING, PCWSTR, implement},
};

#[implement(IMMNotificationClient)]
struct Notifications(Sink);

// The Core Audio contract provides a NUL-terminated string for the duration of
// the callback. Cap what we copy and distinguish missing defaults from bad IDs.
fn endpoint_id(ptr: &PCWSTR) -> Result<Option<String>, ()> {
    if ptr.is_null() {
        return Ok(None);
    }
    for i in 0..512 {
        // SAFETY: read one unit at a time, stopping at the first terminator.
        if unsafe { *ptr.0.add(i) } == 0 {
            return if i == 0 {
                Err(())
            } else {
                Ok(utf16(unsafe { std::slice::from_raw_parts(ptr.0, i + 1) }))
            };
        }
    }
    Err(())
}

impl Notifications_Impl {
    fn endpoint(&self, id: &PCWSTR, state: &'static str) {
        if let Ok(Some(id)) = endpoint_id(id) {
            self.0.send(AUDIO_LOSS, Change::Endpoint { id, state });
        } else {
            self.0.lost(AUDIO_LOSS);
        }
    }
}
impl IMMNotificationClient_Impl for Notifications_Impl {
    fn OnDeviceStateChanged(&self, id: &PCWSTR, state: DEVICE_STATE) -> windows::core::Result<()> {
        let state = state_name(state);
        self.endpoint(id, state);
        Ok(())
    }
    fn OnDeviceAdded(&self, id: &PCWSTR) -> windows::core::Result<()> {
        self.endpoint(id, "added");
        Ok(())
    }
    fn OnDeviceRemoved(&self, id: &PCWSTR) -> windows::core::Result<()> {
        self.endpoint(id, "removed");
        Ok(())
    }
    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        role: ERole,
        id: &PCWSTR,
    ) -> windows::core::Result<()> {
        if let Some(slot) = slot(flow, role) {
            match endpoint_id(id) {
                Ok(id) => self.0.send(AUDIO_LOSS, Change::Default { slot, id }),
                Err(()) => self.0.lost(AUDIO_LOSS),
            }
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}
fn state_name(state: DEVICE_STATE) -> &'static str {
    match state {
        DEVICE_STATE_ACTIVE => "available",
        DEVICE_STATE_DISABLED => "disabled",
        DEVICE_STATE_NOTPRESENT => "not present",
        DEVICE_STATE_UNPLUGGED => "unplugged",
        _ => "state unknown",
    }
}

fn slot(flow: EDataFlow, role: ERole) -> Option<usize> {
    let direction = match flow {
        RENDER => 0,
        CAPTURE => 3,
        _ => return None,
    };
    let role = match role {
        CONSOLE => 0,
        MULTIMEDIA => 1,
        COMMUNICATIONS => 2,
        _ => return None,
    };
    Some(direction + role)
}
struct Com;
impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: balances a successful CoInitializeEx on this thread.
        unsafe {
            CoUninitialize();
        }
    }
}

pub struct Registration {
    enumerator: IMMDeviceEnumerator,
    client: Option<IMMNotificationClient>,
    baseline: [Option<Option<String>>; 6],
    _com: Com,
}
impl Registration {
    pub fn new(sink: Sink) -> Result<Self, String> {
        // SAFETY: the writer owns the COM apartment and releases the interfaces before it.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(code)?;
            let com = Com;
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER).map_err(code)?;
            let baseline = baseline(&enumerator);
            let client = Notifications(sink).into();
            enumerator
                .RegisterEndpointNotificationCallback(&client)
                .map_err(code)?;
            Ok(Self {
                baseline,
                enumerator,
                client: Some(client),
                _com: com,
            })
        }
    }
    pub fn defaults(&self) -> [Option<Option<String>>; 6] {
        self.baseline.clone()
    }
    pub fn unregister(&mut self) {
        if let Some(client) = self.client.take() {
            // SAFETY: the writer still owns the enumerator and COM apartment.
            unsafe {
                let _ = self
                    .enumerator
                    .UnregisterEndpointNotificationCallback(&client);
            }
        }
    }
    pub fn state(&self, id: &str) -> Option<&'static str> {
        // SAFETY: called on the writer's COM apartment.
        let state = unsafe {
            self.enumerator
                .GetDevice(&HSTRING::from(id))
                .ok()?
                .GetState()
                .ok()?
        };
        Some(state_name(state))
    }
    pub fn name(&self, id: &str) -> Option<String> {
        // SAFETY: the writer owns all temporary COM references and the variant.
        unsafe {
            let device = self.enumerator.GetDevice(&HSTRING::from(id)).ok()?;
            let store = device.OpenPropertyStore(STGM_READ).ok()?;
            let mut value = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
            let mut buffer = [0u16; 256];
            let result = PropVariantToString(&value, &mut buffer)
                .ok()
                .and_then(|()| utf16(&buffer));
            let _ = PropVariantClear(&mut value);
            result
        }
    }
}
impl Drop for Registration {
    fn drop(&mut self) {
        self.unregister();
    }
}
fn baseline(enumerator: &IMMDeviceEnumerator) -> [Option<Option<String>>; 6] {
    let mut result: [Option<Option<String>>; 6] = Default::default();
    for flow in [eRender, eCapture] {
        for role in [eConsole, eMultimedia, eCommunications] {
            // SAFETY: GetId returns task-allocator memory and we release it before the next call.
            let endpoint = unsafe {
                match enumerator.GetDefaultAudioEndpoint(flow, role) {
                    Ok(device) => device.GetId().ok().and_then(|id| {
                        let value = endpoint_id(&PCWSTR(id.0)).ok();
                        CoTaskMemFree(Some(id.0.cast()));
                        value
                    }),
                    Err(e) if e.code().0 as u32 == 0x80070490 => Some(None),
                    Err(_) => None,
                }
            };
            result[slot(flow, role).unwrap()] = endpoint;
        }
    }
    result
}
fn code(error: windows::core::Error) -> String {
    format!("core_audio_{:08x}", error.code().0 as u32)
}
