//! Native Windows DPAPI (Data Protection API) bridge mirroring BitChord's DesktopWindowsCrypto.kt.
//! Used both to seal stored session cookies under the current Windows user account and to unwrap
//! Chromium's Local State master encryption key when importing a browser YouTube Music session.

#[cfg(target_os = "windows")]
mod imp {
    use std::ptr::null_mut;
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN,
    };

    pub fn dpapi_protect(plain: &[u8]) -> Option<Vec<u8>> {
        if plain.is_empty() {
            return None;
        }
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: plain.len() as u32,
            pbData: plain.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: null_mut(),
        };

        unsafe {
            CryptProtectData(
                &in_blob,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
            .ok()?;

            if out_blob.pbData.is_null() || out_blob.cbData == 0 {
                return None;
            }
            let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
            let result = slice.to_vec();
            let _ = LocalFree(HLOCAL(out_blob.pbData as _));
            Some(result)
        }
    }

    pub fn dpapi_unprotect(sealed: &[u8]) -> Option<Vec<u8>> {
        if sealed.is_empty() {
            return None;
        }
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: sealed.len() as u32,
            pbData: sealed.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: null_mut(),
        };

        unsafe {
            CryptUnprotectData(
                &in_blob,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
            .ok()?;

            if out_blob.pbData.is_null() || out_blob.cbData == 0 {
                return None;
            }
            let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
            let result = slice.to_vec();
            let _ = LocalFree(HLOCAL(out_blob.pbData as _));
            Some(result)
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    pub fn dpapi_protect(plain: &[u8]) -> Option<Vec<u8>> {
        if plain.is_empty() {
            return None;
        }
        Some(plain.to_vec())
    }

    pub fn dpapi_unprotect(sealed: &[u8]) -> Option<Vec<u8>> {
        if sealed.is_empty() {
            return None;
        }
        Some(sealed.to_vec())
    }
}

pub use imp::{dpapi_protect, dpapi_unprotect};
