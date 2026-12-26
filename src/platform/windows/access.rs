//! Who may open a file, as an access list of Windows.

use std::ffi::c_void;
use std::fs::File;
use std::io::{self, ErrorKind};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{
    ERROR_SUCCESS, GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE, LocalFree,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_FILE_OBJECT, SetSecurityInfo,
};
use windows_sys::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, DACL_SECURITY_INFORMATION, EqualSid, GetAce,
    GetSecurityDescriptorControl, GetTokenInformation, IsWellKnownSid, PROTECTED_DACL_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, SE_DACL_PROTECTED, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
    UNPROTECTED_DACL_SECURITY_INFORMATION, WinBuiltinAdministratorsSid, WinLocalSystemSid,
};
use windows_sys::Win32::Storage::FileSystem::{
    CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    WRITE_DAC,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Kinds of entries in an access list.
const ALLOWS: u8 = 0;
const DENIES: u8 = 1;
/// More than a `TOKEN_USER` together with the longest identifier, counted in units that align it.
const USER_BUFFER_LENGTH: usize = 32;

/// Whether only the current user can open the file, apart from administrators and the system,
/// who can read every file anyway.
pub fn is_private(file: &File) -> io::Result<bool> {
    let user = User::current()?;
    let rules = Rules::of(file)?;
    if rules.list.is_null() {
        // Without a list, everybody has access.
        return Ok(false);
    }
    // SAFETY: the list belongs to the rules, which are still there.
    let count = unsafe { (*rules.list).AceCount };
    for index in 0..count {
        if !is_harmless(rules.entry(index.into())?, &user) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn is_harmless(entry: *const ACE_HEADER, user: &User) -> bool {
    // SAFETY: the pointer comes from the system, and every entry starts with this header.
    match unsafe { (*entry).AceType } {
        DENIES => true,
        ALLOWS => {
            // SAFETY: an entry of this kind ends with an identifier that starts at `SidStart`.
            unsafe {
                let holder: PSID =
                    (&raw const (*entry.cast::<ACCESS_ALLOWED_ACE>()).SidStart).cast_mut().cast();
                EqualSid(holder, user.identifier()) != 0
                    || IsWellKnownSid(holder, WinLocalSystemSid) != 0
                    || IsWellKnownSid(holder, WinBuiltinAdministratorsSid) != 0
            }
        }
        _ => false,
    }
}

/// Creates a new file that only the current user can open. The rules are given while creating it,
/// so that nobody can open it in between.
pub fn create_private_file(path: &Path) -> io::Result<File> {
    let mut units: Vec<u16> = path.as_os_str().encode_wide().collect();
    if units.contains(&0) {
        return Err(ErrorKind::InvalidInput.into());
    }
    units.push(0);
    let rules = Rules::for_only(&User::current()?)?;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: rules.descriptor,
        bInheritHandle: 0,
    };
    // SAFETY: the path ends with a zero, and the rules live until the call is over.
    let handle = unsafe {
        CreateFileW(
            units.as_ptr(),
            GENERIC_READ | GENERIC_WRITE | WRITE_DAC,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            &attributes,
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle was just opened and belongs to nobody else.
    Ok(unsafe { File::from_raw_handle(handle) })
}

/// Gives a file made by `create_private_file` the access list of another one.
pub fn copy_permissions(from: &Path, to: &File) -> io::Result<()> {
    let rules = Rules::of(&File::open(from)?)?;
    let inheritance = if rules.is_protected()? {
        PROTECTED_DACL_SECURITY_INFORMATION
    } else {
        UNPROTECTED_DACL_SECURITY_INFORMATION
    };
    // SAFETY: the handle is open, and the list belongs to the rules, which are still there.
    check_code(unsafe {
        SetSecurityInfo(
            to.as_raw_handle(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | inheritance,
            null_mut(),
            null_mut(),
            rules.list,
            null_mut(),
        )
    })
}

/// An access list in memory that belongs to the system.
struct Rules {
    descriptor: PSECURITY_DESCRIPTOR,
    /// Lies inside the descriptor.
    list: *mut ACL,
}

impl Rules {
    fn of(file: &File) -> io::Result<Self> {
        let mut rules = Self { descriptor: null_mut(), list: null_mut() };
        // SAFETY: the handle is open, and both results are written to `rules`.
        check_code(unsafe {
            GetSecurityInfo(
                file.as_raw_handle(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                null_mut(),
                null_mut(),
                &mut rules.list,
                null_mut(),
                &mut rules.descriptor,
            )
        })?;
        Ok(rules)
    }

    fn for_only(user: &User) -> io::Result<Self> {
        // `P` keeps out the rules of the directory, and `FA` is full access.
        let text = format!("D:P(A;;FA;;;{})", user.to_text()?);
        let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let mut rules = Self { descriptor: null_mut(), list: null_mut() };
        // SAFETY: the text ends with a zero, and the length is optional.
        check(unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                SDDL_REVISION_1,
                &mut rules.descriptor,
                null_mut(),
            )
        })?;
        Ok(rules)
    }

    fn entry(&self, index: u32) -> io::Result<*const ACE_HEADER> {
        let mut entry: *mut c_void = null_mut();
        // SAFETY: the list is valid, and the system refuses an index outside of it.
        check(unsafe { GetAce(self.list, index, &mut entry) })?;
        Ok(entry.cast())
    }

    /// Whether the rules of the directory are kept out.
    fn is_protected(&self) -> io::Result<bool> {
        let (mut control, mut revision) = (0, 0);
        // SAFETY: the descriptor is valid, and both numbers are written.
        check(unsafe { GetSecurityDescriptorControl(self.descriptor, &mut control, &mut revision) })?;
        Ok(control & SE_DACL_PROTECTED != 0)
    }
}

impl Drop for Rules {
    fn drop(&mut self) {
        // SAFETY: the system allocated this memory for us, and it is freed only here.
        unsafe { LocalFree(self.descriptor) };
    }
}

/// The user who runs this program.
struct User {
    /// A `TOKEN_USER`, followed by the identifier that it points to.
    information: Box<[u64; USER_BUFFER_LENGTH]>,
}

impl User {
    fn current() -> io::Result<Self> {
        let mut token = null_mut();
        // SAFETY: the handle of the own process is always valid, and `token` receives the new one.
        check(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) })?;
        // SAFETY: the handle was just opened and belongs to nobody else.
        let token = unsafe { OwnedHandle::from_raw_handle(token) };
        // Boxed, because the identifier must not move after its address was stored.
        let mut information = Box::new([0; USER_BUFFER_LENGTH]);
        let mut used = 0;
        // SAFETY: the buffer is writable for the given number of bytes.
        check(unsafe {
            GetTokenInformation(
                token.as_raw_handle(),
                TokenUser,
                information.as_mut_ptr().cast(),
                size_of_val(&*information) as u32,
                &mut used,
            )
        })?;
        Ok(Self { information })
    }

    fn identifier(&self) -> PSID {
        // SAFETY: `current` filled in a `TOKEN_USER`, and the buffer is aligned for it.
        unsafe { (*self.information.as_ptr().cast::<TOKEN_USER>()).User.Sid }
    }

    /// Such as `S-1-5-21-...-1001`.
    fn to_text(&self) -> io::Result<String> {
        let mut text = null_mut();
        // SAFETY: the identifier is valid as long as `self`.
        check(unsafe { ConvertSidToStringSidW(self.identifier(), &mut text) })?;
        // SAFETY: the system returned a text that ends with a zero and that is freed only here.
        unsafe {
            let length = (0..).take_while(|&index| *text.add(index) != 0).count();
            let copy = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
            LocalFree(text.cast());
            Ok(copy)
        }
    }
}

fn check(succeeded: i32) -> io::Result<()> {
    if succeeded == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

fn check_code(code: u32) -> io::Result<()> {
    if code == ERROR_SUCCESS { Ok(()) } else { Err(io::Error::from_raw_os_error(code.cast_signed())) }
}
