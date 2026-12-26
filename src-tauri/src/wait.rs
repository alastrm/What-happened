//! One shutdown signal and up to two channel signals. All are auto-reset.
use crate::event_log::{Failure, Subscription};
use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    time::Duration,
};
use windows::Win32::{
    Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects},
};

pub struct Wake(OwnedHandle);
impl Wake {
    pub fn new() -> windows::core::Result<Self> {
        // SAFETY: CreateEventW returns a new kernel handle. Transfer sole ownership.
        unsafe {
            Ok(Self(OwnedHandle::from_raw_handle(
                CreateEventW(None, false, false, None)?.0,
            )))
        }
    }
    pub fn shutdown(&self) {
        // SAFETY: self keeps the signal alive for the call.
        unsafe {
            let _ = SetEvent(HANDLE(self.0.as_raw_handle()));
        }
    }
    pub fn wait<'a>(
        &self,
        subscriptions: impl Iterator<Item = &'a mut Subscription>,
        timeout: Duration,
    ) -> Result<(), Failure> {
        let mut signals = [HANDLE(self.0.as_raw_handle()); 3];
        let mut sources = [None, None];
        let mut count = 1;
        for (i, sub) in subscriptions.enumerate() {
            signals[i + 1] = sub.signal();
            sources[i] = Some(sub);
            count += 1;
        }
        // SAFETY: the borrowed sources and shutdown handle outlive this finite wait.
        let result = unsafe {
            WaitForMultipleObjects(
                &signals[..count],
                false,
                timeout.as_millis().clamp(1, 60000) as u32,
            )
        };
        if result == WAIT_TIMEOUT || result == WAIT_OBJECT_0 {
            return Ok(());
        }
        if result.0 < count as u32 {
            // The wait consumed the signal. EvtNext must run without a second wait.
            sources[result.0 as usize - 1].take().unwrap().wake();
            return Ok(());
        }
        Err(windows::core::Error::from_thread().into())
    }
}
