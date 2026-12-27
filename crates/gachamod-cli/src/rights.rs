//! Who may open the pipe gachamod listens on, said out loud instead of left to Windows' defaults: the user who runs
//! gachamod and administrators, and administrators alone while gachamod runs as one. What comes over the pipe is done
//! with gachamod's own rights, in folders every program of the user can change (the data folder, Mods), so a program
//! without those rights must stay out. Why there is no smaller set of commands for it: docs/security.md, "The command
//! line and administrators". Never loosen these.
use std::ffi::c_void;
use std::io;
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW;
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;

/// The list as Windows writes it: full access for Windows itself (SY) and administrators (BA), and for the user.
fn list(admin: bool) -> io::Result<String> {
    Ok(if admin { "D:P(A;;GA;;;SY)(A;;GA;;;BA)".into() } else { format!("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;{})", crate::connect::user()?) })
}

/// Make the pipe with these rights. `make` gets a SECURITY_ATTRIBUTES that is good for that call only. `admin`: gachamod
/// runs as administrator.
pub fn with<T>(admin: bool, make: impl FnOnce(*mut c_void) -> T) -> io::Result<T> {
    let text: Vec<u16> = list(admin)?.encode_utf16().chain([0]).collect();
    unsafe {
        let mut sd = std::ptr::null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(text.as_ptr(), 1, &mut sd, std::ptr::null_mut()) == 0 { return Err(io::Error::last_os_error()); }
        let mut sa = SECURITY_ATTRIBUTES { nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 };
        let made = make((&mut sa as *mut SECURITY_ATTRIBUTES).cast());
        LocalFree(sd.cast());
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_user_and_administrators_are_on_the_list() {
        let who = |l: String| -> Vec<String> { l.split("(A;;GA;;;").skip(1).map(|x| x.trim_end_matches(')').to_string()).collect() };
        assert_eq!(who(list(true).unwrap()), ["SY", "BA"]);
        assert_eq!(who(list(false).unwrap()), ["SY", "BA", &crate::connect::user().unwrap()]);
        // P: nothing comes on top from somewhere else
        assert!(list(true).unwrap().starts_with("D:P(") && list(false).unwrap().starts_with("D:P("));
    }
}
