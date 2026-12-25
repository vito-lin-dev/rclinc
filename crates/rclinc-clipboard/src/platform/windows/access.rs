//! Who may use the files and pipes of the daemon on Windows.
//!
//! What a process creates gets a default access list: a pipe can be read by
//! everybody, and a file inherits what its directory allows. So everything private
//! is created with a list that names nobody but the current user. Setting the list
//! afterwards would leave a moment in which others can open it.

use std::{
    fs::File,
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::Path,
    ptr::null_mut,
};

use interprocess::os::windows::security_descriptor::{AsSecurityDescriptor, SecurityDescriptor};
use widestring::{U16CStr, U16CString};
use windows_sys::Win32::{
    Foundation::{ERROR_SUCCESS, GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE, LocalFree},
    Security::{
        ACCESS_ALLOWED_ACE, ACL,
        Authorization::{ConvertSidToStringSidW, GetSecurityInfo, SE_KERNEL_OBJECT},
        DACL_SECURITY_INFORMATION, GetAce, GetSecurityDescriptorControl, GetTokenInformation,
        OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SE_DACL_PROTECTED,
        SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
    },
    Storage::FileSystem::{
        CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE,
    },
    System::{
        SystemServices::{ACCESS_ALLOWED_ACE_TYPE, ACCESS_DENIED_ACE_TYPE},
        Threading::{GetCurrentProcess, OpenProcessToken},
    },
};

/// Describes an object that belongs to the current user and that nobody else may
/// use. `P` keeps the directory from adding entries. Naming the owner matters:
/// what an elevated process creates may otherwise belong to all administrators.
pub(super) fn current_user_only() -> io::Result<SecurityDescriptor> {
    let user = current_user()?;
    let text = U16CString::from_str(format!("O:{user}D:P(A;;FA;;;{user})"))
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    SecurityDescriptor::deserialize(&text)
}

/// Creates a file only the current user can access. Fails if it exists already.
pub fn create_private_file(path: &Path) -> io::Result<File> {
    let descriptor = current_user_only()?;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or_default(),
        lpSecurityDescriptor: descriptor.as_sd().cast_mut(),
        bInheritHandle: 0,
    };
    let path = U16CString::from_os_str(path)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    // SAFETY: the path is terminated, and it, the attributes and the descriptor
    // they point to are alive during the call. The template may be null.
    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            &raw const attributes,
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle is valid, and nothing else owns it.
    Ok(unsafe { File::from_raw_handle(handle) })
}

/// The security identifier of the user this process runs as.
pub fn current_user() -> io::Result<String> {
    let mut token = null_mut();
    // SAFETY: the handle of the own process is always valid, and `token` is valid
    // for writing.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle is valid, and nothing else owns it.
    let token = unsafe { OwnedHandle::from_raw_handle(token) };

    // The structure is followed by the identifier it points to, which takes at most
    // 68 bytes. Numbers of 64 bits give the alignment the structure needs.
    let mut buffer = [0_u64; 16];
    let mut length = 0;
    // SAFETY: the buffer is valid for writing its whole size.
    let done = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buffer.as_mut_ptr().cast(),
            u32::try_from(size_of_val(&buffer)).unwrap_or_default(),
            &raw mut length,
        )
    };
    if done == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the call succeeded, so the buffer starts with this structure. The
    // identifier it points to is in the same buffer.
    unsafe { sid_text((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid) }
}

/// Writes an identifier in the form `S-1-...`.
///
/// # Safety
///
/// `sid` must point to a valid identifier.
unsafe fn sid_text(sid: PSID) -> io::Result<String> {
    let mut text = null_mut();
    // SAFETY: the caller guarantees a valid identifier; `text` is valid for writing.
    if unsafe { ConvertSidToStringSidW(sid, &raw mut text) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the call succeeded, so this is a terminated text that we have to
    // free. It is not used afterwards.
    unsafe {
        let result = U16CStr::from_ptr_str(text).to_string_lossy();
        LocalFree(text.cast());
        Ok(result)
    }
}

/// Who may use a file or a pipe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessList {
    /// Identifier of the owner, who can always change the list.
    pub owner: String,
    /// Whether the list ignores what the directory allows.
    pub protected: bool,
    /// Whether an entry allows something, and the identifier it is about.
    pub entries: Vec<(bool, String)>,
}

impl AccessList {
    /// Reads the list of an open file or pipe.
    pub fn of(object: &File) -> io::Result<Self> {
        let (mut owner, mut list) = (null_mut(), null_mut());
        let mut descriptor = null_mut();
        // SAFETY: the handle is open, all pointers are valid for writing, and those
        // that are not needed may be null.
        let result = unsafe {
            GetSecurityInfo(
                object.as_raw_handle(),
                SE_KERNEL_OBJECT,
                OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                &raw mut owner,
                null_mut(),
                &raw mut list,
                null_mut(),
                &raw mut descriptor,
            )
        };
        if result != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(result.cast_signed()));
        }
        // SAFETY: the call succeeded, so owner and list point into the descriptor,
        // which stays allocated until it is freed below.
        unsafe {
            let read = Self::from_parts(owner, list, descriptor);
            LocalFree(descriptor);
            read
        }
    }

    /// # Safety
    ///
    /// `owner` and `list` must belong to the valid descriptor `descriptor`.
    unsafe fn from_parts(
        owner: PSID,
        list: *const ACL,
        descriptor: PSECURITY_DESCRIPTOR,
    ) -> io::Result<Self> {
        if list.is_null() {
            return Err(io::Error::other("no list: everybody has full access"));
        }
        let (mut control, mut revision) = (0, 0);
        // SAFETY: the caller guarantees a valid descriptor.
        let done = unsafe {
            GetSecurityDescriptorControl(descriptor, &raw mut control, &raw mut revision)
        };
        if done == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut entries = Vec::new();
        // SAFETY: the caller guarantees a valid list.
        for index in 0..unsafe { (*list).AceCount } {
            let mut entry = null_mut();
            // SAFETY: the index is below the number of entries.
            if unsafe { GetAce(list, index.into(), &raw mut entry) } == 0 {
                return Err(io::Error::last_os_error());
            }
            let entry = entry.cast::<ACCESS_ALLOWED_ACE>();
            // SAFETY: every entry begins with this header.
            let kind = u32::from(unsafe { (*entry).Header.AceType });
            if kind != ACCESS_ALLOWED_ACE_TYPE && kind != ACCESS_DENIED_ACE_TYPE {
                // Laid out in another way. Its number makes the list differ from ours.
                entries.push((true, format!("entry of kind {kind}")));
                continue;
            }
            // SAFETY: entries that allow and entries that deny have the same
            // layout, with the identifier at the end.
            let user = unsafe { sid_text((&raw mut (*entry).SidStart).cast())? };
            entries.push((kind == ACCESS_ALLOWED_ACE_TYPE, user));
        }
        Ok(Self {
            // SAFETY: the caller guarantees a valid owner.
            owner: unsafe { sid_text(owner)? },
            protected: control & SE_DACL_PROTECTED != 0,
            entries,
        })
    }

    /// Whether no other person has access. Unlike [`Self::is_private`], this accepts what
    /// Windows gives to all files in the directories of a user: access for the system and
    /// for administrators, who could take it anyway.
    pub fn keeps_others_out(&self) -> io::Result<bool> {
        const SYSTEM: &str = "S-1-5-18";
        const ADMINISTRATORS: &str = "S-1-5-32-544";
        let user = current_user()?;
        let is_fine = |sid: &str| sid == user || sid == SYSTEM || sid == ADMINISTRATORS;
        let mut entries = self.entries.iter();
        Ok(is_fine(&self.owner) && entries.all(|(allowed, sid)| !allowed || is_fine(sid)))
    }

    /// Whether nobody but the current user has access.
    pub fn is_private(&self) -> io::Result<bool> {
        let user = current_user()?;
        let expected = Self {
            entries: vec![(true, user.clone())],
            protected: true,
            owner: user,
        };
        Ok(*self == expected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_and_administrators_are_no_other_people() {
        let user = current_user().unwrap();
        let entry = |sid: &str| (true, sid.to_owned());
        let list = |entries| AccessList {
            owner: user.clone(),
            protected: false,
            entries,
        };
        let usual = vec![entry("S-1-5-18"), entry("S-1-5-32-544"), entry(&user)];
        assert!(list(usual.clone()).keeps_others_out().unwrap());
        assert!(!list(usual.clone()).is_private().unwrap());
        // Everybody, all users who are logged in, and an entry of an unknown kind.
        for other in ["S-1-1-0", "S-1-5-11", "entry of kind 9"] {
            let entries = [&usual[..], &[entry(other)]].concat();
            assert!(!list(entries).keeps_others_out().unwrap(), "{other}");
        }
        let denied = [&usual[..], &[(false, "S-1-1-0".to_owned())]].concat();
        assert!(list(denied).keeps_others_out().unwrap());
    }
}
