//! Two-click installer: this same exe, saved as `instalar-barra-delphos.exe` (or started with `--instalar`), puts itself in
//! place as the WinRust bar. When WinRust is missing it first installs the official release, after checking its SHA-256.
//! Mirrors delphos\instalar-tudo.ps1 + instalar.ps1, without a script in a folder the user could change before it runs elevated.
use std::{
    env, fs,
    io::Write,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    thread::sleep,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    System::Console::AllocConsole,
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::{MB_ICONERROR, MB_ICONINFORMATION, MB_SETFOREGROUND, MessageBoxW, SW_SHOWNORMAL}},
};
use winrust_common::proc;

const WINRUST_URL: &str = "https://github.com/Lemxy/WinRust/releases/download/v0.5.8/WinRust.exe";
/// SHA-256 of WinRust.exe v0.5.8; the same line is in delphos\hashes.txt (a test keeps the two equal).
const WINRUST_SHA256: &str = "71956dee41e9dffea4fb0a6dca06f73d60803c864e2c0dc2552f1227e142e5de";
const COMPONENTS: [&str; 6] = ["rust-search", "rtaskmgr-win32", "topbar", "wiztree", "photoview", "rust-settings"];
/// Bar preferences written only where no choice was made yet (same as instalar-tudo.ps1).
const PREFS: [(&str, &str); 6] = [("lang.txt", "pt"), ("side.txt", "bottom"), ("bar-opacity.txt", "30"), ("bar-size.txt", "1"), ("autohide.txt", "0"), ("align-left.txt", "0")];
/// Task priority 4 (normal): the scheduler's default 7 leaves the bar, and every app it opens, below normal.
const PRIORITY: &str = "foreach($n in 'topbar','rs-launcher'){try{$t=Get-ScheduledTask -TaskName $n -ErrorAction Stop;$t.Settings.Priority=4;Set-ScheduledTask -InputObject $t -ErrorAction Stop|Out-Null}catch{}}";
const NO_WINDOW: u32 = 0x0800_0000;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// A double click passes no arguments, so the file name asks for it; a browser may add " (1)" to a second download.
fn by_name(stem: &str) -> bool {
    stem.to_lowercase().starts_with("instalar")
}

/// Started by the setup wizard (delphos\instalador): no console and no message boxes, the exit code reports the result.
fn wizard() -> bool {
    env::args().any(|a| a == "--assistente")
}

pub(crate) fn requested() -> bool {
    env::args().skip(1).any(|a| a == "--instalar") || env::current_exe().ok().and_then(|p| p.file_stem().map(|s| by_name(&s.to_string_lossy()))).unwrap_or(false)
}

fn sha256_hex(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

fn known(var: &str) -> Result<PathBuf, String> {
    env::var_os(var).map(PathBuf::from).ok_or_else(|| format!("variável {var} ausente"))
}

/// Only System32 programs, by full path: this process is elevated, a PATH lookup could pick up a planted exe.
fn system(exe: &str, args: &[&str]) -> Result<(), String> {
    let path = known("SystemRoot")?.join("System32").join(exe);
    let st = Command::new(&path).args(args).creation_flags(NO_WINDOW).status().map_err(|e| format!("{exe}: {e}"))?;
    if st.success() { Ok(()) } else { Err(format!("{exe} terminou com o código {}", st.code().unwrap_or(-1))) }
}

struct Log(Option<fs::File>);

impl Log {
    fn say(&mut self, s: &str) {
        println!("{s}");
        if let Some(f) = &mut self.0 {
            let _ = writeln!(f, "{s}");
        }
    }
}

fn install_winrust(pf: &Path, log: &mut Log) -> Result<(), String> {
    // under Program Files: only administrators can write there, so the checked file is the one that runs
    let work = pf.join("WinRust-Delphos-instalador");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|e| format!("pasta temporária: {e}"))?;
    let exe = work.join("WinRust.exe");
    log.say("Baixando o WinRust oficial v0.5.8...");
    let r = (|| {
        system("curl.exe", &["-fsSL", "--retry", "2", "--max-time", "600", "-o", &exe.to_string_lossy(), WINRUST_URL]).map_err(|e| format!("download do WinRust falhou ({e}): confira a internet"))?;
        let got = sha256_hex(&fs::read(&exe).map_err(|e| e.to_string())?);
        if got != WINRUST_SHA256 {
            return Err("o WinRust baixado não confere com o hash conhecido: não foi usado".to_string());
        }
        log.say("Download conferido (SHA-256). Instalando o WinRust, pode levar alguns minutos...");
        // its own output goes to this console; it also starts the original bar, replaced right after
        let mut cmd = Command::new(&exe);
        if wizard() {
            cmd.creation_flags(NO_WINDOW); // the wizard shows its own progress
        }
        let st = cmd.arg("install").args(COMPONENTS).args(["--lang", "pt", "--yes"]).status().map_err(|e| format!("WinRust.exe: {e}"))?;
        if !st.success() {
            log.say("Aviso: algum componente do WinRust falhou (veja acima). Seguindo com a barra.");
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(&work);
    r
}

/// Theme and preferences: the theme becomes Delphos, custom colours are put aside (they would cover the theme's).
fn style(log: &mut Log) -> Result<(), String> {
    let cfg = known("ProgramData")?.join("WinRust");
    fs::create_dir_all(&cfg).map_err(|e| e.to_string())?;
    let f = |n: &str| cfg.join(n);
    if f("style.txt").is_file() && !f("style.bak").exists() {
        fs::copy(f("style.txt"), f("style.bak")).map_err(|e| e.to_string())?;
    }
    if f("colors.txt").is_file() && !f("colors.bak").exists() {
        fs::rename(f("colors.txt"), f("colors.bak")).map_err(|e| e.to_string())?;
    }
    fs::write(f("style.txt"), "delphos").map_err(|e| e.to_string())?;
    for (n, v) in PREFS {
        // 85 was the default before the Liquid Glass bar: a PC still on it (never changed) gets the clear glass too
        let old_default = n == "bar-opacity.txt" && fs::read_to_string(f(n)).is_ok_and(|s| s.trim() == "85");
        if !f(n).exists() || old_default {
            fs::write(f(n), v).map_err(|e| e.to_string())?;
        }
    }
    log.say("Tema Delphos ativado.");
    Ok(())
}

fn bars_but_me() -> Vec<u32> {
    let me = std::process::id();
    proc::pids("topbar.exe").into_iter().filter(|&p| p != me).collect()
}

fn install(log: &mut Log) -> Result<(), String> {
    // read before anything is renamed: this exe may be the installed bar itself (`topbar.exe --instalar`)
    let me = fs::read(env::current_exe().map_err(|e| e.to_string())?).map_err(|e| format!("não consegui ler o instalador: {e}"))?;
    let pf = known("ProgramFiles")?;
    let dir = pf.join("topbar");
    let bar = dir.join("topbar.exe");
    if !bar.is_file() {
        install_winrust(&pf, log)?;
        if !bar.is_file() {
            return Err("o WinRust não instalou a barra (topbar)".to_string());
        }
    }
    // WinRust's auto-update would put the original bar back; a missing task is fine
    if system("schtasks.exe", &["/change", "/tn", "WinRust-update", "/disable"]).is_ok() {
        log.say("Atualização automática do WinRust desligada (ela traria a barra original de volta).");
    }
    let orig = dir.join("topbar.original.exe");
    if !orig.is_file() {
        fs::copy(&bar, &orig).map_err(|e| format!("cópia da barra original: {e}"))?;
        log.say("Barra original guardada em topbar.original.exe.");
    }
    // a running exe cannot be overwritten but can be renamed
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let old = dir.join(format!("topbar.exe.{stamp}.old"));
    fs::rename(&bar, &old).map_err(|e| format!("não consegui trocar a barra: {e}"))?;
    if let Err(e) = fs::write(&bar, &me) {
        let _ = fs::rename(&old, &bar); // put the previous bar back rather than leave none
        return Err(format!("não consegui gravar a barra nova: {e}"));
    }
    log.say("Barra Delphos copiada para C:\\Program Files\\topbar.");
    style(log)?;
    let ps = known("SystemRoot")?.join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let _ = Command::new(ps).args(["-NoProfile", "-NonInteractive", "-Command", PRIORITY]).creation_flags(NO_WINDOW).status();
    bars_but_me().into_iter().for_each(proc::kill);
    sleep(Duration::from_secs(1));
    system("schtasks.exe", &["/run", "/tn", "topbar"]).map_err(|e| format!("não consegui iniciar a barra: {e}"))?;
    for _ in 0..30 {
        if !bars_but_me().is_empty() {
            return Ok(());
        }
        sleep(Duration::from_millis(500));
    }
    Err("a barra foi instalada mas não iniciou: reinicie o PC".to_string())
}

fn message(text: &str, icon: u32) {
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("Barra Delphos").as_ptr(), icon | MB_SETFOREGROUND) };
}

pub(crate) fn main() {
    if !proc::elevated() {
        // the UAC prompt is the confirmation; the elevated copy does the work and reports
        let me = env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let r = unsafe { ShellExecuteW(std::ptr::null_mut(), wide("runas").as_ptr(), wide(&me).as_ptr(), wide("--instalar").as_ptr(), std::ptr::null(), SW_SHOWNORMAL) };
        if r as isize <= 32 {
            message("Instalação cancelada: é preciso aceitar o pedido de administrador.", MB_ICONERROR);
        }
        return;
    }
    let wizard = wizard();
    if !wizard {
        unsafe { AllocConsole() };
    }
    let path = known("ProgramData").map(|p| p.join("WinRust").join("instalar-delphos.log")).ok();
    if let Some(d) = path.as_ref().and_then(|p| p.parent()) {
        let _ = fs::create_dir_all(d);
    }
    let mut log = Log(path.as_ref().and_then(|p| fs::OpenOptions::new().create(true).append(true).open(p).ok()));
    log.say("Barra Delphos: instalando...");
    match install(&mut log) {
        Ok(()) => {
            log.say("PRONTO");
            if wizard {
                return;
            }
            message("Barra Delphos instalada e rodando.\n\nPara voltar à barra original: WinRust.exe → Remover tudo, ou delphos\\instalar.ps1 -Desfazer.", MB_ICONINFORMATION);
        }
        Err(e) => {
            log.say(&format!("ERRO: {e}"));
            if wizard {
                std::process::exit(1);
            }
            let at = path.map(|p| p.display().to_string()).unwrap_or_default();
            message(&format!("A instalação não terminou:\n{e}\n\nDetalhes em {at}"), MB_ICONERROR);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_mode_by_file_name() {
        assert!(by_name("instalar-barra-delphos"));
        assert!(by_name("instalar-barra-delphos (1)"), "a second download keeps working");
        assert!(by_name("Instalar-Barra-Delphos"));
        assert!(!by_name("topbar"), "the installed bar must never run the installer");
        assert!(!by_name("topbar.original"));
    }

    #[test]
    fn winrust_hash_matches_hashes_txt() {
        let list = include_str!("../../../delphos/hashes.txt");
        let line = list.lines().find(|l| l.trim_end().ends_with(" WinRust.exe")).expect("WinRust.exe in hashes.txt");
        assert_eq!(line.split_whitespace().next(), Some(WINRUST_SHA256));
    }

    #[test]
    fn sha256_known_value() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
