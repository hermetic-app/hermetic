//! Panic-contained C ABI for the Hermetic portable core.

use std::{panic::AssertUnwindSafe, ptr, slice};

use hermetic_core::{PROTOCOL_VERSION, ProtocolErrorKind};

/// Status values returned by the C ABI.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HermeticStatus {
    Ok = 0,
    InvalidArgument = 1,
    UnsupportedProtocol = 2,
    InternalFailure = 3,
}

/// Rust-owned response storage. Callers treat this as opaque.
pub struct HermeticResponse {
    bytes: Box<[u8]>,
}

#[unsafe(no_mangle)]
pub extern "C" fn hermetic_protocol_version() -> u32 {
    PROTOCOL_VERSION
}

/// Handle a borrowed command buffer and return a Rust-owned response.
///
/// `input` remains owned by the caller and only needs to be valid for this
/// call. On success, `out_response` must be released exactly once with
/// `hermetic_response_free`. On failure it is set to null.
///
/// # Safety
///
/// `input` must point to `input_len` readable bytes. `out_response` must be a
/// valid writable pointer. Neither pointer may be null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hermetic_handle_command(
    input: *const u8,
    input_len: usize,
    out_response: *mut *mut HermeticResponse,
) -> HermeticStatus {
    if out_response.is_null() {
        return HermeticStatus::InvalidArgument;
    }

    // SAFETY: `out_response` was checked for null and the caller guarantees it
    // is writable.
    unsafe { ptr::write(out_response, ptr::null_mut()) };

    if input.is_null() || input_len == 0 {
        return HermeticStatus::InvalidArgument;
    }

    catch_ffi(|| {
        // SAFETY: the caller guarantees `input` points to `input_len` readable
        // bytes, and the slice is used only for the duration of this call.
        let command = unsafe { slice::from_raw_parts(input, input_len) };
        match hermetic_core::handle_command(command) {
            Ok(bytes) => {
                let response = Box::new(HermeticResponse {
                    bytes: bytes.into_boxed_slice(),
                });
                // SAFETY: `out_response` remains valid for this call.
                unsafe { ptr::write(out_response, Box::into_raw(response)) };
                HermeticStatus::Ok
            }
            Err(error) => match error.kind() {
                ProtocolErrorKind::InvalidRequest => HermeticStatus::InvalidArgument,
                ProtocolErrorKind::UnsupportedProtocol => HermeticStatus::UnsupportedProtocol,
                ProtocolErrorKind::Internal => HermeticStatus::InternalFailure,
            },
        }
    })
}

/// Return a borrowed view of response bytes.
///
/// # Safety
///
/// `response` must be null or a live pointer returned by
/// `hermetic_handle_command` that has not been released.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hermetic_response_bytes(response: *const HermeticResponse) -> *const u8 {
    if response.is_null() {
        return ptr::null();
    }

    // SAFETY: non-null response pointers originate from
    // `hermetic_handle_command` and remain valid until released.
    // SAFETY: the response contract guarantees the allocation is live.
    let bytes = unsafe { &*ptr::addr_of!((*response).bytes) };
    bytes.as_ptr()
}

/// Return the length of the borrowed response byte view.
///
/// # Safety
///
/// `response` must be null or a live pointer returned by
/// `hermetic_handle_command` that has not been released.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hermetic_response_len(response: *const HermeticResponse) -> usize {
    if response.is_null() {
        return 0;
    }

    // SAFETY: non-null response pointers originate from
    // `hermetic_handle_command` and remain valid until released.
    // SAFETY: the response contract guarantees the allocation is live.
    let bytes = unsafe { &*ptr::addr_of!((*response).bytes) };
    bytes.len()
}

/// Release a response returned by `hermetic_handle_command`.
///
/// A null pointer is ignored. Any non-null pointer must be released exactly
/// once and must not be used afterwards.
///
/// # Safety
///
/// `response` must be null or a live pointer returned by
/// `hermetic_handle_command` that has not previously been released.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hermetic_response_free(response: *mut HermeticResponse) {
    if !response.is_null() {
        // SAFETY: upheld by the caller contract above.
        drop(unsafe { Box::from_raw(response) });
    }
}

fn catch_ffi(operation: impl FnOnce() -> HermeticStatus) -> HermeticStatus {
    std::panic::catch_unwind(AssertUnwindSafe(operation)).unwrap_or(HermeticStatus::InternalFailure)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROBE_COMMAND: &[u8] = include_bytes!("../../../fixtures/protocol/probe-command.json");

    #[test]
    fn null_and_empty_arguments_are_rejected() {
        let mut response = ptr::null_mut();

        // SAFETY: pointers are intentionally null to exercise validation.
        let null_input = unsafe { hermetic_handle_command(ptr::null(), 1, &raw mut response) };
        assert_eq!(null_input, HermeticStatus::InvalidArgument);
        assert!(response.is_null());

        // SAFETY: pointer is valid but the empty length is intentionally invalid.
        let empty_input =
            unsafe { hermetic_handle_command(PROBE_COMMAND.as_ptr(), 0, &raw mut response) };
        assert_eq!(empty_input, HermeticStatus::InvalidArgument);

        // SAFETY: null out pointer is intentionally invalid.
        let null_output = unsafe {
            hermetic_handle_command(PROBE_COMMAND.as_ptr(), PROBE_COMMAND.len(), ptr::null_mut())
        };
        assert_eq!(null_output, HermeticStatus::InvalidArgument);
    }

    #[test]
    fn malformed_and_unsupported_commands_have_stable_statuses() {
        let malformed = br"{";
        let mut response = ptr::null_mut();
        // SAFETY: both input and output pointers are valid for the call.
        let malformed_status = unsafe {
            hermetic_handle_command(malformed.as_ptr(), malformed.len(), &raw mut response)
        };
        assert_eq!(malformed_status, HermeticStatus::InvalidArgument);
        assert!(response.is_null());

        let unsupported = br#"{"protocol_version":99,"request_id":"version-test","command":{"type":"probe","nonce":"n"}}"#;
        // SAFETY: both input and output pointers are valid for the call.
        let unsupported_status = unsafe {
            hermetic_handle_command(unsupported.as_ptr(), unsupported.len(), &raw mut response)
        };
        assert_eq!(unsupported_status, HermeticStatus::UnsupportedProtocol);
        assert!(response.is_null());
    }

    #[test]
    fn responses_can_be_allocated_read_and_released_repeatedly() {
        for _ in 0..128 {
            let mut response = ptr::null_mut();
            // SAFETY: both input and output pointers are valid for the call.
            let status = unsafe {
                hermetic_handle_command(
                    PROBE_COMMAND.as_ptr(),
                    PROBE_COMMAND.len(),
                    &raw mut response,
                )
            };
            assert_eq!(status, HermeticStatus::Ok);
            assert!(!response.is_null());
            // SAFETY: response is live until the release below.
            assert!(!unsafe { hermetic_response_bytes(response) }.is_null());
            // SAFETY: response is live until the release below.
            assert!(unsafe { hermetic_response_len(response) } > 0);
            // SAFETY: this is the single release of a live response.
            unsafe { hermetic_response_free(response) };
        }
    }

    #[test]
    fn ffi_panics_are_contained() {
        let status = catch_ffi(|| panic!("synthetic boundary panic"));
        assert_eq!(status, HermeticStatus::InternalFailure);
    }
}
