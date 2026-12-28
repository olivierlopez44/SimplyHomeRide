//! Lecture d'une clé ANT+ restée sur son pilote d'origine (libusb0), que `nusb` ne sait pas ouvrir.
use std::ffi::{c_char, c_int, c_void, CStr};
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;

// Début des structures de `lusb0_usb.h` : la suite n'est pas lue.
#[repr(C)]
struct Device {
    next: *mut Device,
    prev: *mut Device,
    filename: [c_char; 512],
    bus: *mut c_void,
    descriptor: [u8; 18],
}
#[repr(C)]
struct Bus {
    next: *mut Bus,
    prev: *mut Bus,
    dirname: [c_char; 512],
    devices: *mut Device,
}
type Handle = *mut c_void;
type Transfer = unsafe extern "C" fn(Handle, c_int, *mut u8, c_int, c_int) -> c_int;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(lib: *mut c_void, name: *const c_char) -> *mut c_void;
}
/// Seulement celle installée avec le pilote, dans System32.
const SYSTEM32: u32 = 0x800;
const TIMED_OUT: c_int = -116;

/// La bibliothèque n'accepte qu'un utilisateur à la fois, et la clé aussi.
static ONE: Mutex<()> = Mutex::new(());

/// Envoie les trames `setup` puis transmet tout ce que la clé reçoit, tant que `out` est écouté.
pub fn listen(setup: &[Vec<u8>], out: UnboundedSender<Vec<u8>>) -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let name: Vec<u16> = "libusb0.dll\0".encode_utf16().collect();
    let lib = unsafe { LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), SYSTEM32) };
    if lib.is_null() {
        return Err("libusb0.dll introuvable".into());
    }
    let find = |n: &CStr| {
        let f = unsafe { GetProcAddress(lib, n.as_ptr()) };
        if f.is_null() { Err(format!("libusb0.dll sans {n:?}")) } else { Ok(f) }
    };
    // Types repris de `lusb0_usb.h`.
    unsafe {
        let init: unsafe extern "C" fn() = std::mem::transmute(find(c"usb_init")?);
        let find_busses: unsafe extern "C" fn() -> c_int = std::mem::transmute(find(c"usb_find_busses")?);
        let find_devices: unsafe extern "C" fn() -> c_int = std::mem::transmute(find(c"usb_find_devices")?);
        let busses: unsafe extern "C" fn() -> *mut Bus = std::mem::transmute(find(c"usb_get_busses")?);
        let open: unsafe extern "C" fn(*mut Device) -> Handle = std::mem::transmute(find(c"usb_open")?);
        let close: unsafe extern "C" fn(Handle) -> c_int = std::mem::transmute(find(c"usb_close")?);
        let configure: unsafe extern "C" fn(Handle, c_int) -> c_int = std::mem::transmute(find(c"usb_set_configuration")?);
        let claim: unsafe extern "C" fn(Handle, c_int) -> c_int = std::mem::transmute(find(c"usb_claim_interface")?);
        let release: unsafe extern "C" fn(Handle, c_int) -> c_int = std::mem::transmute(find(c"usb_release_interface")?);
        let write: Transfer = std::mem::transmute(find(c"usb_bulk_write")?);
        let read: Transfer = std::mem::transmute(find(c"usb_bulk_read")?);

        init();
        find_busses();
        find_devices();
        let mut key = std::ptr::null_mut();
        let mut bus = busses();
        while let Some(b) = bus.as_ref() {
            let mut dev = b.devices;
            while let Some(d) = dev.as_ref() {
                // fabricant 0x0FCF, produit 0x1008 ou 0x1009
                if matches!(d.descriptor[8..12], [0xCF, 0x0F, 8 | 9, 0x10]) {
                    key = dev;
                }
                dev = d.next;
            }
            bus = b.next;
        }
        if key.is_null() {
            return Err("clé absente".into());
        }
        let h = open(key);
        if h.is_null() {
            return Err("ouverture refusée".into());
        }
        let send = |f: &[u8]| write(h, 0x01, f.as_ptr().cast_mut(), f.len() as c_int, 1000) == f.len() as c_int;
        let run = || {
            if configure(h, 1) < 0 || claim(h, 0) < 0 {
                return Err("clé occupée par une autre appli".to_string());
            }
            for f in setup {
                if !send(f) {
                    return Err("la clé ne répond pas".into());
                }
                std::thread::sleep(crate::diag::ant_pause(f));
            }
            let mut buf = [0u8; 64];
            while !out.is_closed() {
                match read(h, 0x81, buf.as_mut_ptr(), buf.len() as c_int, 200) {
                    n @ 1.. => drop(out.send(buf[..n as usize].to_vec())),
                    0 | TIMED_OUT => {}
                    e => return Err(format!("clé débranchée ? (erreur {e})")),
                }
            }
            Ok(())
        };
        let r = run();
        // Remise à zéro : la clé cesse d'écouter.
        send(&setup[0]);
        std::thread::sleep(Duration::from_millis(100));
        release(h, 0);
        close(h);
        r
    }
}
