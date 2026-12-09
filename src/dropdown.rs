//! Dropdown režim (kao Yakuake/Guake): `rterm --dropdown`.
//!
//! Prvi poziv pokreće terminal bez okvira na vrhu ekrana. Svaki sledeći poziv
//! samo javi već pokrenutoj instanci (preko unix socket-a) da se sakrije ili
//! pokaže — zato se `rterm --dropdown` veže na prečicu u labwc-u.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;

pub fn socket_path() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(dir) => PathBuf::from(dir).join("rterm-dropdown.sock"),
        // Bez XDG_RUNTIME_DIR: /tmp sa korisničkim ID-jem da se korisnici ne mešaju
        None => PathBuf::from(format!("/tmp/rterm-dropdown-{}.sock", uid())),
    }
}

/// ID korisnika: vlasnik /proc/self je korisnik koji je pokrenuo proces
fn uid() -> u32 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self").map(|m| m.uid()).unwrap_or(0)
}

/// Ako dropdown već radi, pošalji mu "toggle" i vrati true.
pub fn send_toggle() -> bool {
    match UnixStream::connect(socket_path()) {
        Ok(mut s) => s.write_all(b"toggle\n").is_ok(),
        Err(_) => false,
    }
}

/// Postaje "glavna" dropdown instanca: sluša na socket-u i za svaku
/// poruku "toggle" poziva `on_toggle` (iz pozadinskog thread-a).
pub fn listen(on_toggle: impl Fn() + Send + 'static) -> std::io::Result<()> {
    let path = socket_path();
    // Ostao fajl od instance koja se srušila — niko ne sluša, pa ga brišemo
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    let listener = UnixListener::bind(&path)?;
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut line = String::new();
            if BufReader::new(stream).read_line(&mut line).is_ok() && line.trim() == "toggle" {
                on_toggle();
            }
        }
    });
    Ok(())
}

/// Briše socket pri izlasku
pub fn cleanup() {
    let _ = std::fs::remove_file(socket_path());
}
