use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

/// Mengembalikan jalur file di sebelah executable (`.exe`).
pub fn jalur_di_dekat_exe(nama_file: &str) -> PathBuf {
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(dir) = exe_path.parent() {
            return dir.join(nama_file);
        }
    }
    PathBuf::from(nama_file)
}

/// Menulis satu baris log ke `fikifow_animus_debug.log` di sebelah `.exe`.
pub fn tulis_log_file(kategori: &str, pesan: &str) {
    let jalur = jalur_di_dekat_exe("fikifow_animus_debug.log");
    let waktu = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&jalur) {
        let _ = writeln!(file, "[{}] [{}] {}", waktu, kategori, pesan);
    }
}

/// Memasang panic hook global agar setiap crash/panic menulis file `fikifow_animus_crash_log.txt`
/// tepat di sebelah `.exe` untuk memudahkan debugging.
pub fn pasang_panic_hook_crash_log() {
    let hook_bawaan = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let jalur = jalur_di_dekat_exe("fikifow_animus_crash_log.txt");
        let waktu = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let lokasi = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown location".to_string());
        let pesan_panic = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "Unknown panic payload".to_string()
        };
        let backtrace = std::backtrace::Backtrace::force_capture();

        let isi = format!(
            "=== FIKIFOW ANIMUS CRASH REPORT ===\n\
             Time     : {}\n\
             Location : {}\n\
             Reason   : {}\n\
             Thread   : {:?}\n\n\
             Backtrace:\n{}\n",
            waktu,
            lokasi,
            pesan_panic,
            std::thread::current().name(),
            backtrace
        );

        let _ = std::fs::write(&jalur, &isi);
        tulis_log_file("CRASH", &format!("{} @ {}", pesan_panic, lokasi));
        hook_bawaan(info);
    }));
}
