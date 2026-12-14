//! Per-user installation without administrator rights:
//!
//! * `--install`: copies the program (with the sensor helper and the licences) to
//!   %LOCALAPPDATA%\Programs\Windows Stats, adds a Start menu shortcut and an entry in
//!   Settings > Apps (HKCU), optionally starts it with Windows, and launches it;
//! * `--uninstall` (what Settings > Apps runs): closes the running app, removes the autostart
//!   value, the shortcut, the Apps entry and the program folder; the settings folder only when
//!   the user says so. Nothing outside the user's profile is touched;
//! * updates (see `update.rs`) unpack the new release inside the program folder and swap it in
//!   by renaming files (`swap_in`), so the new version only ever runs from the installation.

use crate::i18n::{t, tf};
use crate::util::{pcwstr, wide};
use std::path::{Path, PathBuf};
use windows::core::{Interface, PCWSTR};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::{RegDeleteTreeW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, REG_SZ};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_OK, MB_YESNO};

const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\WindowsStats";

pub fn install_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("Programs").join("Windows Stats")
}

fn shortcut_path() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join(r"Microsoft\Windows\Start Menu\Programs").join("Windows Stats.lnk")
}

fn message(text: &str, flags: windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_STYLE) -> windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_RESULT {
    let title = wide("Windows Stats");
    let text = wide(text);
    unsafe { MessageBoxW(None, pcwstr(&text), pcwstr(&title), flags) }
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<u64> {
    std::fs::create_dir_all(to)?;
    let mut size = 0;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            size += copy_dir(&e.path(), &target)?;
        } else {
            size += std::fs::copy(e.path(), &target)?;
        }
    }
    Ok(size)
}

fn set_sz(name: &str, value: &str) {
    let k = wide(UNINSTALL_KEY);
    let n = wide(name);
    let v = wide(value);
    unsafe {
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, pcwstr(&k), pcwstr(&n), REG_SZ.0, Some(v.as_ptr() as *const _), (v.len() * 2) as u32);
    }
}

fn set_dword(name: &str, value: u32) {
    let k = wide(UNINSTALL_KEY);
    let n = wide(name);
    unsafe {
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, pcwstr(&k), pcwstr(&n), REG_DWORD.0, Some(&value as *const u32 as *const _), 4);
    }
}

fn create_shortcut(target: &Path, lnk: &Path) -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let t = wide(&target.display().to_string());
        let dir = wide(&target.parent().map(|p| p.display().to_string()).unwrap_or_default());
        let desc = wide("Windows Stats");
        link.SetPath(pcwstr(&t))?;
        link.SetWorkingDirectory(pcwstr(&dir))?;
        link.SetDescription(pcwstr(&desc))?;
        link.SetIconLocation(pcwstr(&t), 0)?;
        let file: IPersistFile = link.cast()?;
        let l = wide(&lnk.display().to_string());
        file.Save(pcwstr(&l), true)?;
        Ok(())
    }
}

/// Close a running instance and wait for it (up to ~5 s); true when one was running.
fn close_running() -> bool {
    let pid = crate::cli::running_pid();
    if !crate::cli::quit_running() {
        return false;
    }
    match pid {
        // its window goes first; the process, and the files it holds, a moment later
        Some(pid) => wait_for_exit(pid, std::time::Duration::from_secs(10)),
        None => {
            for _ in 0..50 {
                std::thread::sleep(std::time::Duration::from_millis(100));
                if !crate::cli::post_running(windows::Win32::UI::WindowsAndMessaging::WM_NULL) {
                    break;
                }
            }
        }
    }
    true
}

/// A file another process still has open (sharing or lock violation).
fn in_use(e: &std::io::Error) -> bool {
    matches!(e.raw_os_error(), Some(32 | 33))
}

/// `copy_files`, tried again for up to `limit` while a file is still in use: the copy that was
/// just closed, and its sensor helper, let go of their files a moment after they are told to.
fn copy_files_patiently(exe: &Path, dir: &Path, limit: std::time::Duration) -> std::io::Result<u64> {
    let start = std::time::Instant::now();
    loop {
        match copy_files(exe, dir) {
            Err(e) if in_use(&e) && start.elapsed() < limit => {
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            result => return result,
        }
    }
}

/// The files of a release that make up an installation, besides WindowsStats.exe: the licence
/// texts and notices, and the folders of the sensor helper and the licences. Anything else in
/// a release archive (Kur.cmd, translated readmes) is not installed.
const PAYLOAD_FILES: [&str; 3] = ["LICENSE.txt", "THIRD-PARTY-NOTICES.txt", "README.md"];
const PAYLOAD_DIRS: [&str; 2] = ["sensors", "licenses"];

/// Copy the program next to `exe` (with the helper, licences and notices) into `dir`.
pub(crate) fn copy_files(exe: &Path, dir: &Path) -> std::io::Result<u64> {
    let src = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut size: u64 = 0;
    std::fs::create_dir_all(dir)?;
    size += std::fs::copy(exe, dir.join("WindowsStats.exe"))?;
    for f in PAYLOAD_FILES {
        if src.join(f).exists() {
            size += std::fs::copy(src.join(f), dir.join(f))?;
        }
    }
    for d in PAYLOAD_DIRS {
        if src.join(d).is_dir() {
            size += copy_dir(&src.join(d), &dir.join(d))?;
        }
    }
    Ok(size)
}

/// Where an update unpacks the new release: a folder inside the installation.
pub const STAGING: &str = ".update";
/// What a replaced file is renamed to until the previous version has exited.
const OLD_SUFFIX: &str = ".old";

/// The release files in `staged` (paths relative to it), the program last.
fn payload(staged: &Path) -> std::io::Result<Vec<PathBuf>> {
    fn walk(root: &Path, rel: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
        for e in std::fs::read_dir(root.join(rel))? {
            let e = e?;
            let r = rel.join(e.file_name());
            if e.file_type()?.is_dir() {
                walk(root, &r, out)?;
            } else {
                out.push(r);
            }
        }
        Ok(())
    }
    if !staged.join("WindowsStats.exe").is_file() {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "WindowsStats.exe is not in the release"));
    }
    let mut out = Vec::new();
    for d in PAYLOAD_DIRS {
        if staged.join(d).is_dir() {
            walk(staged, Path::new(d), &mut out)?;
        }
    }
    for f in PAYLOAD_FILES {
        if staged.join(f).is_file() {
            out.push(PathBuf::from(f));
        }
    }
    out.push(PathBuf::from("WindowsStats.exe"));
    Ok(out)
}

/// `<name>.old`, or `<name>.<n>.old` while an earlier one is still in use.
fn old_name(target: &Path) -> PathBuf {
    let name = target.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let free = |p: &Path| !p.exists() || std::fs::remove_file(p).is_ok();
    let first = target.with_file_name(format!("{name}{OLD_SUFFIX}"));
    if free(&first) {
        return first;
    }
    for n in 1..100 {
        let p = target.with_file_name(format!("{name}.{n}{OLD_SUFFIX}"));
        if free(&p) {
            return p;
        }
    }
    target.with_file_name(format!("{name}.{}{OLD_SUFFIX}", std::process::id()))
}

/// A release moved into the installation file by file. Each file it replaces is renamed to
/// `<name>.old` first: Windows lets a running program and its loaded libraries be renamed (not
/// deleted), so the running copy keeps working until it exits, and `undo` can put it all back.
pub struct Swap {
    /// (file in the installation, where it came from, where the replaced file went)
    moved: Vec<(PathBuf, PathBuf, Option<PathBuf>)>,
}

/// Move the release unpacked in `staged` into the installation `dir` (same volume: both are in
/// the installation, so every move is a rename). Nothing is left half done: a failure puts the
/// files moved so far back.
pub fn swap_in(staged: &Path, dir: &Path) -> std::io::Result<Swap> {
    let mut swap = Swap { moved: Vec::new() };
    for rel in payload(staged)? {
        let (from, to) = (staged.join(&rel), dir.join(&rel));
        let step = || -> std::io::Result<Option<PathBuf>> {
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let old = if to.exists() {
                let o = old_name(&to);
                std::fs::rename(&to, &o)?;
                Some(o)
            } else {
                None
            };
            if let Err(e) = std::fs::rename(&from, &to) {
                if let Some(o) = &old {
                    let _ = std::fs::rename(o, &to);
                }
                return Err(e);
            }
            Ok(old)
        };
        match step() {
            Ok(old) => swap.moved.push((to, from, old)),
            Err(e) => {
                swap.undo();
                return Err(std::io::Error::new(e.kind(), format!("{}: {e}", rel.display())));
            }
        }
    }
    Ok(swap)
}

impl Swap {
    /// Put the replaced files back (the new version did not take over).
    pub fn undo(mut self) {
        for (to, from, old) in self.moved.drain(..).rev() {
            if std::fs::rename(&to, &from).is_err() {
                let _ = std::fs::remove_file(&to);
            }
            match old {
                Some(o) => {
                    if let Err(e) = std::fs::rename(&o, &to) {
                        crate::log!("update: could not restore {}: {e}", to.display());
                    }
                }
                // a folder the release brought along goes again once it is empty
                None => {
                    if let Some(parent) = to.parent() {
                        let _ = std::fs::remove_dir(parent);
                    }
                }
            }
        }
    }
}

/// Remove what updates left in the installation `dir`: the replaced files (`*.old`, in use
/// until the previous version exited) and unpacked downloads, except one this process is
/// still working on. Whatever is still in use stays for the next start.
pub fn clean_update_leftovers(dir: &Path) {
    fn walk(d: &Path, depth: u32) {
        let Ok(entries) = std::fs::read_dir(d) else { return };
        for e in entries.flatten() {
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() {
                if depth < 4 && e.file_name() != STAGING {
                    walk(&e.path(), depth + 1);
                }
            } else if e.file_name().to_string_lossy().ends_with(OLD_SUFFIX) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    walk(dir, 0);
    let own = format!("-{}", std::process::id());
    if let Ok(entries) = std::fs::read_dir(dir.join(STAGING)) {
        for e in entries.flatten() {
            if !e.file_name().to_string_lossy().ends_with(&own) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    let _ = std::fs::remove_dir(dir.join(STAGING));
}

/// Size of the installation in `dir`, without update leftovers (for the Apps entry).
fn installed_size(dir: &Path) -> u64 {
    fn walk(d: &Path, depth: u32) -> u64 {
        let Ok(entries) = std::fs::read_dir(d) else { return 0 };
        let mut size = 0;
        for e in entries.flatten() {
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() {
                if depth < 4 && e.file_name() != STAGING {
                    size += walk(&e.path(), depth + 1);
                }
            } else if !e.file_name().to_string_lossy().ends_with(OLD_SUFFIX) {
                size += e.metadata().map_or(0, |m| m.len());
            }
        }
        size
    }
    walk(dir, 0)
}

fn same_path(a: &str, b: &Path) -> bool {
    let norm = |s: &str| s.trim_end_matches('\\').to_lowercase();
    norm(a) == norm(&b.display().to_string())
}

/// After an update: the Apps entry shows the version now installed in `dir`. Only an entry
/// that describes this installation is changed; the Start menu entry and the autostart value
/// are not touched (an update only replaces program files).
fn record_version(dir: &Path) {
    let registered = crate::util::reg_sz_hkcu(UNINSTALL_KEY, "InstallLocation").is_some_and(|l| same_path(&l, dir));
    if registered {
        set_sz("DisplayVersion", crate::about::VERSION);
        set_dword("EstimatedSize", (installed_size(dir) / 1024) as u32);
    }
}

pub fn install(quiet: bool) {
    let Ok(exe) = std::env::current_exe() else { return };
    let src = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let dir = install_dir();
    if src == dir {
        if !quiet {
            message(&t("install.already"), MB_OK | MB_ICONINFORMATION);
        }
        return;
    }
    let was_running = close_running();
    let size = match copy_files_patiently(&exe, &dir, std::time::Duration::from_secs(15)) {
        Ok(size) => size,
        Err(e) => {
            crate::log!("install failed: {e}");
            if !quiet {
                message(&tf("install.failed", &[("err", &e.to_string())]), MB_OK | MB_ICONWARNING);
            } else if was_running {
                // bring back whatever is installed rather than leave the user without it
                let _ = std::process::Command::new(dir.join("WindowsStats.exe")).spawn();
            }
            return;
        }
    };
    let installed = register(&dir, size);
    crate::log!("installed to {}", dir.display());
    // the autostart value points at the installed copy
    if quiet {
        // scripted (winget, scripts): no questions, no autostart; started again only if the
        // install closed a running copy, so an upgrade does not leave the taskbar without it.
        // winget waits for this process only; a caller that waits for every process it
        // started (PowerShell's Start-Process -Wait) keeps waiting while the app runs.
        if was_running {
            let _ = std::process::Command::new(&installed).spawn();
        }
        return;
    }
    if message(&t("install.autostart"), MB_YESNO | MB_ICONQUESTION) == IDYES {
        crate::util::set_autostart_path(&installed, true);
    }
    let _ = std::process::Command::new(&installed).spawn();
    message(&tf("install.done", &[("dir", &dir.display().to_string())]), MB_OK | MB_ICONINFORMATION);
}

/// `--updated <pid>`: the running copy (`pid`) swapped this release into the installation and
/// started it from there (see `update::start_download`). Tell it that we took over, wait for it
/// to exit and bring the Apps entry up to date; the normal start follows (it cleans up the
/// replaced files). The settings, the autostart value and the Start menu entry stay as they are.
pub fn updated(pid: u32) {
    crate::update::signal_ready(pid);
    wait_for_exit(pid, std::time::Duration::from_secs(20));
    if crate::update::can_install() {
        let dir = install_dir();
        record_version(&dir);
        // the previous version is gone: its files can go too (what its sensor helper still
        // holds for a moment goes with the cleanup a while after the start)
        clean_update_leftovers(&dir);
        crate::log!("updated to {} in {}", crate::about::VERSION, dir.display());
    }
}

/// `--update <pid>`: how versions up to 0.2.0 hand over. They unpack the release in %TEMP% and
/// start it there with this argument; it waits for the running copy (`pid`) to exit, copies
/// this release over the per-user installation and starts it. The settings, the autostart
/// value and the Start menu entry stay as they are.
pub fn update(pid: u32) {
    let Ok(exe) = std::env::current_exe() else { return };
    let dir = install_dir();
    if exe.parent() == Some(dir.as_path()) {
        return;
    }
    // the running copy closes once it hears from us (it stays if we never answer)
    crate::update::signal_ready(pid);
    wait_for_exit(pid, std::time::Duration::from_secs(20));
    // the sensor helper leaves a moment after the app; retry while its files are still in use
    let mut result = copy_files(&exe, &dir);
    for _ in 0..30 {
        if result.is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
        result = copy_files(&exe, &dir);
    }
    match result {
        Ok(_) => {
            record_version(&dir);
            crate::log!("updated to {} in {}", crate::about::VERSION, dir.display());
        }
        Err(e) => {
            crate::log!("update failed: {e}");
            message(&tf("update.install_failed", &[("err", &e.to_string())]), MB_OK | MB_ICONWARNING);
        }
    }
    // start whatever is installed now: the new version, or the old one if copying failed
    let _ = std::process::Command::new(dir.join("WindowsStats.exe")).spawn();
}

/// Wait up to `limit` for process `pid` to end (returns at once if it is already gone).
fn wait_for_exit(pid: u32, limit: std::time::Duration) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            let _ = WaitForSingleObject(h, limit.as_millis() as u32);
            let _ = CloseHandle(h);
        }
    }
}

/// The Start menu shortcut and the Settings > Apps entry for the copy in `dir`.
fn register(dir: &Path, size: u64) -> PathBuf {
    let installed = dir.join("WindowsStats.exe");
    if let Err(e) = create_shortcut(&installed, &shortcut_path()) {
        crate::log!("install: shortcut failed: {e}");
    }
    let quoted = format!("\"{}\"", installed.display());
    set_sz("DisplayName", "Windows Stats");
    set_sz("DisplayVersion", crate::about::VERSION);
    set_sz("Publisher", "Windows Stats");
    set_sz("DisplayIcon", &installed.display().to_string());
    set_sz("InstallLocation", &dir.display().to_string());
    set_sz("UninstallString", &format!("{quoted} --uninstall"));
    set_sz("QuietUninstallString", &format!("{quoted} --uninstall --quiet"));
    set_dword("NoModify", 1);
    set_dword("NoRepair", 1);
    set_dword("EstimatedSize", (size / 1024) as u32);
    installed
}

pub fn uninstall(quiet: bool) {
    if !quiet && message(&t("install.confirm_uninstall"), MB_YESNO | MB_ICONQUESTION) != IDYES {
        return;
    }
    close_running();
    crate::util::set_autostart(false);
    let _ = std::fs::remove_file(shortcut_path());
    let k = wide(UNINSTALL_KEY);
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, pcwstr(&k));
    }
    if !quiet && message(&t("install.remove_settings"), MB_YESNO | MB_ICONQUESTION) == IDYES {
        let _ = std::fs::remove_dir_all(crate::util::config_dir());
    }
    // the running executable cannot delete its own folder: a hidden cmd does it once we exit
    let dir = install_dir();
    if dir.exists() {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script = format!("ping 127.0.0.1 -n 3 > nul & rmdir /s /q \"{}\"", dir.display());
        // raw: cmd.exe does not understand the \" quoting Rust would add
        let _ = std::process::Command::new("cmd.exe").arg("/c").raw_arg(&script).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW).spawn();
    }
    crate::log!("uninstalled");
    if !quiet {
        message(&t("install.removed"), MB_OK | MB_ICONINFORMATION);
    }
    let _ = PCWSTR::null();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A fresh folder under %TEMP% for one test (plain text files only, nothing runs).
    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ws-install-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn write(p: &Path, text: &str) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    fn read(p: &Path) -> String {
        fs::read_to_string(p).unwrap_or_else(|_| format!("<missing {}>", p.display()))
    }

    /// an installed 0.2.0 and an unpacked newer release (with a file that is not installed)
    fn setup(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = scratch(name);
        let (dir, staged) = (root.join("Windows Stats"), root.join("Windows Stats").join(STAGING).join("0.2.1-1").join("files"));
        write(&dir.join("WindowsStats.exe"), "old exe");
        write(&dir.join("LICENSE.txt"), "old licence");
        write(&dir.join("sensors").join("WindowsStats.Sensors.exe"), "old helper");
        write(&dir.join("sensors").join("Old.Only.dll"), "kept");
        write(&staged.join("WindowsStats.exe"), "new exe");
        write(&staged.join("LICENSE.txt"), "new licence");
        write(&staged.join("README.md"), "new readme");
        write(&staged.join("Kur.cmd"), "not installed");
        write(&staged.join("sensors").join("WindowsStats.Sensors.exe"), "new helper");
        write(&staged.join("sensors").join("New.dll"), "new library");
        write(&staged.join("licenses").join("LibreHardwareMonitor.txt"), "new notice");
        (root, dir, staged)
    }

    #[test]
    fn swap_moves_the_release_in_and_keeps_the_replaced_files() {
        let (root, dir, staged) = setup("swap");
        let swap = swap_in(&staged, &dir).unwrap();
        assert_eq!(read(&dir.join("WindowsStats.exe")), "new exe");
        assert_eq!(read(&dir.join("WindowsStats.exe.old")), "old exe");
        assert_eq!(read(&dir.join("LICENSE.txt")), "new licence");
        assert_eq!(read(&dir.join("README.md")), "new readme");
        assert_eq!(read(&dir.join("sensors").join("WindowsStats.Sensors.exe")), "new helper");
        assert_eq!(read(&dir.join("sensors").join("WindowsStats.Sensors.exe.old")), "old helper");
        assert_eq!(read(&dir.join("sensors").join("New.dll")), "new library");
        assert_eq!(read(&dir.join("sensors").join("Old.Only.dll")), "kept");
        assert_eq!(read(&dir.join("licenses").join("LibreHardwareMonitor.txt")), "new notice");
        assert!(!dir.join("Kur.cmd").exists(), "only the installed files move");
        assert!(!dir.join("README.md.old").exists(), "nothing replaced, nothing kept");
        drop(swap);
        // the next start removes the replaced files and the download folder
        clean_update_leftovers(&dir);
        assert!(!dir.join("WindowsStats.exe.old").exists());
        assert!(!dir.join("sensors").join("WindowsStats.Sensors.exe.old").exists());
        assert!(!dir.join(STAGING).exists());
        assert_eq!(read(&dir.join("WindowsStats.exe")), "new exe");
        assert_eq!(read(&dir.join("sensors").join("Old.Only.dll")), "kept");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn undo_puts_the_previous_version_back() {
        let (root, dir, staged) = setup("undo");
        swap_in(&staged, &dir).unwrap().undo();
        assert_eq!(read(&dir.join("WindowsStats.exe")), "old exe");
        assert_eq!(read(&dir.join("LICENSE.txt")), "old licence");
        assert_eq!(read(&dir.join("sensors").join("WindowsStats.Sensors.exe")), "old helper");
        assert!(!dir.join("README.md").exists());
        assert!(!dir.join("sensors").join("New.dll").exists());
        assert!(!dir.join("WindowsStats.exe.old").exists());
        assert!(!dir.join("licenses").exists(), "a folder only the release had goes again");
        assert!(dir.join("sensors").is_dir());
        assert!(dir.exists());
        // the release is back where it was unpacked
        assert_eq!(read(&staged.join("WindowsStats.exe")), "new exe");
        assert_eq!(read(&staged.join("sensors").join("New.dll")), "new library");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_failed_move_leaves_the_installation_as_it_was() {
        use std::os::windows::fs::OpenOptionsExt;
        let (root, dir, staged) = setup("fail");
        // the program is moved last; a handle that shares nothing makes renaming it fail
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(dir.join("WindowsStats.exe")).unwrap();
        let e = swap_in(&staged, &dir).err().expect("the locked file cannot be renamed");
        assert!(e.to_string().contains("WindowsStats.exe"), "{e}");
        drop(lock);
        assert_eq!(read(&dir.join("WindowsStats.exe")), "old exe");
        assert_eq!(read(&dir.join("LICENSE.txt")), "old licence");
        assert_eq!(read(&dir.join("sensors").join("WindowsStats.Sensors.exe")), "old helper");
        assert!(!dir.join("README.md").exists());
        assert!(!dir.join("LICENSE.txt.old").exists());
        assert_eq!(read(&staged.join("LICENSE.txt")), "new licence");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_replaced_file_still_in_use_gets_another_name() {
        use std::os::windows::fs::OpenOptionsExt;
        let root = scratch("oldname");
        let target = root.join("WindowsStats.exe");
        write(&target, "exe");
        write(&root.join("WindowsStats.exe.old"), "previous update, still running");
        assert_eq!(old_name(&target), root.join("WindowsStats.exe.old"), "a free .old is reused");
        write(&root.join("WindowsStats.exe.old"), "previous update, still running");
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(root.join("WindowsStats.exe.old")).unwrap();
        assert_eq!(old_name(&target), root.join("WindowsStats.exe.1.old"));
        drop(lock);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_download_in_progress_is_not_cleaned_up() {
        let root = scratch("clean");
        let own = root.join(STAGING).join(format!("0.2.2-{}", std::process::id()));
        let stale = root.join(STAGING).join("0.2.1-1");
        write(&own.join("files").join("WindowsStats.exe"), "downloading");
        write(&stale.join("files").join("WindowsStats.exe"), "stale");
        write(&root.join("notes.txt.old"), "x");
        clean_update_leftovers(&root);
        assert!(own.join("files").join("WindowsStats.exe").exists());
        assert!(!stale.exists());
        assert!(!root.join("notes.txt.old").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn paths_compare_like_windows() {
        let dir = Path::new(r"C:\Users\Ayşe\AppData\Local\Programs\Windows Stats");
        assert!(same_path(r"c:\users\ayşe\appdata\local\programs\windows stats\", dir));
        assert!(same_path(r"C:\USERS\AYŞE\AppData\Local\Programs\Windows Stats", dir));
        assert!(!same_path(r"D:\Windows Stats", dir));
    }

    /// A release next to `src` and an installed program in `dst` that is held open without
    /// sharing, the way a program that is still exiting holds its own file.
    fn held_install(name: &str) -> (PathBuf, PathBuf, PathBuf, fs::File) {
        use std::os::windows::fs::OpenOptionsExt;
        let root = scratch(name);
        let exe = root.join("src").join("WindowsStats.exe");
        let dst = root.join("dst");
        write(&exe, "new");
        write(&dst.join("WindowsStats.exe"), "old");
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(dst.join("WindowsStats.exe")).unwrap();
        (root, exe, dst, held)
    }

    #[test]
    fn install_waits_for_a_closing_copy_to_let_go_of_its_files() {
        let (root, exe, dst, held) = held_install("in-use");
        let err = copy_files(&exe, &dst).unwrap_err();
        assert!(in_use(&err), "{err}");
        let release = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(600));
            drop(held);
        });
        copy_files_patiently(&exe, &dst, std::time::Duration::from_secs(10)).unwrap();
        release.join().unwrap();
        assert_eq!(fs::read_to_string(dst.join("WindowsStats.exe")).unwrap(), "new");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn install_gives_up_on_a_file_that_stays_in_use() {
        let (root, exe, dst, held) = held_install("stays");
        let start = std::time::Instant::now();
        let err = copy_files_patiently(&exe, &dst, std::time::Duration::from_millis(400)).unwrap_err();
        assert!(in_use(&err), "{err}");
        assert!(start.elapsed() < std::time::Duration::from_secs(3));
        drop(held);
        assert_eq!(fs::read_to_string(dst.join("WindowsStats.exe")).unwrap(), "old");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn install_does_not_wait_on_other_errors() {
        let root = scratch("missing");
        let start = std::time::Instant::now();
        let err = copy_files_patiently(&root.join("WindowsStats.exe"), &root.join("dst"), std::time::Duration::from_secs(10)).unwrap_err();
        assert!(!in_use(&err), "{err}");
        assert!(start.elapsed() < std::time::Duration::from_secs(1));
        let _ = fs::remove_dir_all(root);
    }
}
