// SPDX-License-Identifier: GPL-3.0-or-later
//! Small registry helpers, and reading WinHotKey's hotkeys.

use rkey_core::winhotkey::Entry;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegCloseKey,
    RegDeleteKeyValueW, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, RegSetKeyValueW,
};

use super::{from_wide, wide};

pub fn get_string(root: HKEY, subkey: &str, value: &str) -> Option<String> {
    let (sk, v) = (wide(subkey), wide(value));
    let mut buf = vec![0u16; 2048];
    let mut size = (buf.len() * 2) as u32;
    // SAFETY: buf and size describe a valid buffer; strings are null-terminated.
    let r = unsafe {
        RegGetValueW(
            root,
            sk.as_ptr(),
            v.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut _,
            &mut size,
        )
    };
    (r == ERROR_SUCCESS).then(|| from_wide(&buf))
}

pub fn get_dword(root: HKEY, subkey: &str, value: &str) -> Option<u32> {
    let (sk, v) = (wide(subkey), wide(value));
    let mut out = 0u32;
    let mut size = 4u32;
    // SAFETY: out is a 4-byte buffer and size says so.
    let r = unsafe {
        RegGetValueW(
            root,
            sk.as_ptr(),
            v.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut out as *mut u32 as *mut _,
            &mut size,
        )
    };
    (r == ERROR_SUCCESS).then_some(out)
}

pub fn set_string(root: HKEY, subkey: &str, value: &str, data: &str) -> bool {
    let (sk, v, d) = (wide(subkey), wide(value), wide(data));
    // SAFETY: d is null-terminated and its byte length (with the null) is passed.
    let r = unsafe {
        RegSetKeyValueW(
            root,
            sk.as_ptr(),
            v.as_ptr(),
            REG_SZ,
            d.as_ptr() as *const _,
            (d.len() * 2) as u32,
        )
    };
    r == ERROR_SUCCESS
}

pub fn delete_value(root: HKEY, subkey: &str, value: &str) {
    let (sk, v) = (wide(subkey), wide(value));
    // SAFETY: plain call with null-terminated strings.
    unsafe { RegDeleteKeyValueW(root, sk.as_ptr(), v.as_ptr()) };
}

fn subkeys(root: HKEY, path: &str) -> Vec<String> {
    let p = wide(path);
    let mut key: HKEY = std::ptr::null_mut();
    // SAFETY: key is a valid out pointer; closed below.
    if unsafe { RegOpenKeyExW(root, p.as_ptr(), 0, KEY_READ, &mut key) } != ERROR_SUCCESS {
        return Vec::new();
    }
    let mut out = Vec::new();
    for i in 0.. {
        let mut name = [0u16; 256];
        let mut len = name.len() as u32;
        // SAFETY: name and len describe a valid buffer; other out params may be null.
        let r = unsafe {
            RegEnumKeyExW(
                key,
                i,
                name.as_mut_ptr(),
                &mut len,
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if r != ERROR_SUCCESS {
            break;
        }
        out.push(String::from_utf16_lossy(&name[..len as usize]));
    }
    // SAFETY: opened above.
    unsafe { RegCloseKey(key) };
    out
}

/// WinHotKey's hotkeys for this user, if it was ever set up.
pub fn winhotkey_entries() -> Vec<Entry> {
    let mut out = Vec::new();
    let root = rkey_core::instance::winhotkey_registry_key();
    for name in subkeys(HKEY_CURRENT_USER, &root) {
        let Ok(code) = name.parse::<u32>() else {
            continue;
        };
        let path = format!("{root}\\{name}");
        let s = |v: &str| get_string(HKEY_CURRENT_USER, &path, v).unwrap_or_default();
        out.push(Entry {
            code,
            kind: get_dword(HKEY_CURRENT_USER, &path, "type").unwrap_or(0),
            target: s("target"),
            params: s("params"),
            start: s("start"),
            show_mode: get_dword(HKEY_CURRENT_USER, &path, "showMode").unwrap_or(1),
            description: s("description"),
        });
    }
    out
}
