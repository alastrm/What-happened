use super::{Change, Identity, Sink, USB_LOSS, utf16};
use std::{
    ffi::c_void,
    mem::{offset_of, size_of},
};
use windows::{
    Win32::{
        Devices::{
            DeviceAndDriverInstallation::*, Properties::*, Usb::GUID_DEVINTERFACE_USB_DEVICE,
        },
        Foundation::DEVPROPKEY,
    },
    core::{HSTRING, PCWSTR},
};

pub struct Registration {
    handle: HCMNOTIFICATION,
    context: Option<Box<Sink>>,
}
impl Registration {
    pub fn new(sink: Sink) -> Result<Self, String> {
        let context = Box::new(sink);
        let mut handle = HCMNOTIFICATION::default();
        let filter = CM_NOTIFY_FILTER {
            cbSize: size_of::<CM_NOTIFY_FILTER>() as u32,
            FilterType: CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE,
            u: CM_NOTIFY_FILTER_0 {
                DeviceInterface: CM_NOTIFY_FILTER_0_0 {
                    ClassGuid: GUID_DEVINTERFACE_USB_DEVICE,
                },
            },
            ..Default::default()
        };
        // SAFETY: context remains allocated until the registration is drained.
        let code = unsafe {
            CM_Register_Notification(
                &filter,
                Some((&*context as *const Sink).cast()),
                Some(callback),
                &mut handle,
            )
        };
        if code != CR_SUCCESS {
            return Err(format!("config_manager_{}", code.0));
        }
        Ok(Self {
            handle,
            context: Some(context),
        })
    }
}
impl Drop for Registration {
    fn drop(&mut self) {
        // SAFETY: unregister on the writer, never inside the notification callback.
        if unsafe { CM_Unregister_Notification(self.handle) } != CR_SUCCESS {
            // If Windows could not detach, the context must outlive late callbacks.
            let _ = Box::leak(self.context.take().unwrap());
        }
    }
}
unsafe extern "system" fn callback(
    _: HCMNOTIFICATION,
    context: *const c_void,
    action: CM_NOTIFY_ACTION,
    data: *const CM_NOTIFY_EVENT_DATA,
    size: u32,
) -> u32 {
    if context.is_null() {
        return 0;
    }
    let present = match action {
        CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL => true,
        CM_NOTIFY_ACTION_DEVICEINTERFACEREMOVAL => false,
        _ => return 0,
    };
    const LINK: usize =
        offset_of!(CM_NOTIFY_EVENT_DATA, u) + offset_of!(CM_NOTIFY_EVENT_DATA_0_0, SymbolicLink);
    // SAFETY: Windows owns the callback buffer for this call. Compute the size of
    // the trailing UTF-16 field from the byte count, never from the union's size.
    unsafe {
        let sink = &*context.cast::<Sink>();
        if data.is_null() || (size as usize) < LINK + 2 {
            sink.lost(USB_LOSS);
            return 0;
        }
        let units = ((size as usize - LINK) / 2).min(512);
        let buffer = std::slice::from_raw_parts(data.cast::<u8>().add(LINK).cast::<u16>(), units);
        if let Some(path) = utf16(buffer) {
            sink.send(USB_LOSS, Change::Usb { path, present });
        } else {
            sink.lost(USB_LOSS);
        }
    }
    0
}

fn property(call: impl FnOnce(*mut DEVPROPTYPE, *mut u8, *mut u32) -> CONFIGRET) -> Option<String> {
    let mut buffer = [0u16; 512];
    let mut len = size_of::<[u16; 512]>() as u32;
    let mut ty = DEVPROPTYPE::default();
    if call(&mut ty, buffer.as_mut_ptr().cast(), &mut len) != CR_SUCCESS
        || ty != DEVPROP_TYPE_STRING
        || len as usize > size_of::<[u16; 512]>()
    {
        return None;
    }
    utf16(&buffer[..len as usize / 2])
}
fn node_property(node: u32, key: &DEVPROPKEY) -> Option<String> {
    // SAFETY: property supplies aligned mutable buffers with a checked length.
    property(|ty, buf, len| unsafe { CM_Get_DevNode_PropertyW(node, key, ty, Some(buf), len, 0) })
}
pub(super) fn identity(path: &str) -> Identity {
    let path_utf16 = HSTRING::from(path);
    // SAFETY: input UTF-16 and the output buffers live for each synchronous call.
    let instance = property(|ty, buf, len| unsafe {
        CM_Get_Device_Interface_PropertyW(
            &path_utf16,
            &DEVPKEY_Device_InstanceId,
            ty,
            Some(buf),
            len,
            0,
        )
    });
    let mut name = None;
    let mut class = None;
    if let Some(id) = &instance {
        let mut node = 0;
        let id = HSTRING::from(id.as_str());
        // PHANTOM can find a previously enumerated device after removal.
        if unsafe { CM_Locate_DevNodeW(&mut node, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_PHANTOM) }
            == CR_SUCCESS
        {
            name = node_property(node, &DEVPKEY_Device_FriendlyName)
                .or_else(|| node_property(node, &DEVPKEY_Device_DeviceDesc));
            class = node_property(node, &DEVPKEY_Device_Class);
        }
    }
    Identity {
        id: instance.unwrap_or_else(|| path.to_owned()),
        name,
        class,
    }
}

#[cfg(test)]
#[test]
#[ignore = "checks USB metadata on one currently connected device"]
fn windows_usb_identity() {
    let mut paths = [0u16; 16_384];
    // SAFETY: the test supplies a fixed UTF-16 output buffer. Production never
    // enumerates the interfaces.
    let result = unsafe {
        CM_Get_Device_Interface_ListW(
            &GUID_DEVINTERFACE_USB_DEVICE,
            PCWSTR::null(),
            &mut paths,
            CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
        )
    };
    assert_eq!(result, CR_SUCCESS);
    let path = utf16(&paths).expect("at least one USB interface");
    let facts = identity(&path);
    assert_ne!(facts.id, path, "expected a Windows instance ID");
    assert!(facts.name.is_some(), "expected a device display name");
    println!("Resolved instance ID and name from an existing USB interface");
}
