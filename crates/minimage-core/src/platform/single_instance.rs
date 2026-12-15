/// Win32 Named Pipe single-instance handoff (< 5 ms):
/// - Secondary instance: connects to existing pipe, sends canonicalized CLI path (or `__FOCUS__` / `__EXIT__`), returns `Err(())` -> caller exits immediately!
/// - Primary instance: creates per-session `Local\` mutex + named pipe server on background thread, invoking `on_external(PipeCommand)` whenever another photo is double-clicked in Explorer or installer requests graceful quit!
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum PipeCommand {
    OpenPath(PathBuf),
    FocusWindow,
    ExitApp,
}

#[cfg(target_os = "windows")]
mod win_pipe {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;

    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, ReadFile, WriteFile, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_WRITE,
        FILE_SHARE_NONE, OPEN_EXISTING, PIPE_ACCESS_INBOUND,
    };
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_TYPE_BYTE, PIPE_WAIT,
    };
    use windows::Win32::System::Threading::CreateMutexW;

    use super::PipeCommand;

    // Use `Local\` namespace so multi-user Windows sessions never collide!
    const MUTEX_NAME: &str = "Local\\MinImage_Native_v2_SingleInstance_Mutex";
    const PIPE_NAME: &str = r"\\.\pipe\MinImage_Native_v2_SingleInstance_Pipe";

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    fn canonical_clean_path(p: &PathBuf) -> String {
        let abs = std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
        let raw = abs.to_string_lossy().to_string();
        raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
    }

    pub struct SingleInstanceGuard {
        mutex_raw: isize,
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if self.mutex_raw != 0 {
                unsafe {
                    let _ = CloseHandle(HANDLE(self.mutex_raw as *mut core::ffi::c_void));
                }
                self.mutex_raw = 0;
            }
        }
    }

    /// Sends a graceful shutdown request (`__EXIT__`) to any running primary MinImage instance
    /// (used by `minimage.exe --quit` in the NSIS installer before replacing binaries).
    pub fn send_quit_to_primary() -> bool {
        send_raw_payload("__EXIT__")
    }

    /// Tries to become the primary instance.
    /// Returns `Ok(SingleInstanceGuard)` if we ARE the primary instance (and starts listening on the named pipe).
    /// Returns `Err(())` if another instance is ALREADY running (after forwarding `cli_path` to it in < 5 ms!).
    #[allow(clippy::result_unit_err)]
    pub fn acquire_or_forward<F>(
        cli_path: Option<&PathBuf>,
        on_external: F,
    ) -> Result<SingleInstanceGuard, ()>
    where
        F: Fn(PipeCommand) + Send + 'static,
    {
        let mutex_w = to_wide(MUTEX_NAME);
        let handle = unsafe { CreateMutexW(None, false, PCWSTR(mutex_w.as_ptr())) };
        let Ok(h) = handle else {
            return Ok(SingleInstanceGuard { mutex_raw: 0 });
        };

        let already = unsafe { GetLastError() == ERROR_ALREADY_EXISTS };
        if already {
            unsafe {
                let _ = CloseHandle(h);
            }
            let payload = match cli_path {
                Some(p) => canonical_clean_path(p),
                None => "__FOCUS__".to_string(),
            };
            let _ = send_raw_payload(&payload);
            return Err(());
        }

        // Primary instance: spawn lightweight blocking named-pipe listener thread
        std::thread::Builder::new()
            .name("minimage-ipc-pipe".to_string())
            .spawn(move || {
                let pipe_w = to_wide(PIPE_NAME);
                loop {
                    let pipe = unsafe {
                        CreateNamedPipeW(
                            PCWSTR(pipe_w.as_ptr()),
                            PIPE_ACCESS_INBOUND,
                            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                            4,
                            4096,
                            4096,
                            0,
                            None,
                        )
                    };
                    if pipe == INVALID_HANDLE_VALUE {
                        std::thread::sleep(std::time::Duration::from_millis(250));
                        continue;
                    }

                    let connected = unsafe { ConnectNamedPipe(pipe, None) };
                    if connected.is_ok() || unsafe { GetLastError().0 == 535 } {
                        // 535 = ERROR_PIPE_CONNECTED
                        let mut buf = vec![0u8; 4096];
                        let mut read_len = 0u32;
                        let _ =
                            unsafe { ReadFile(pipe, Some(&mut buf), Some(&mut read_len), None) };
                        let msg = String::from_utf8_lossy(&buf[..read_len as usize])
                            .trim()
                            .to_string();
                        if msg == "__EXIT__" {
                            on_external(PipeCommand::ExitApp);
                            unsafe {
                                let _ = DisconnectNamedPipe(pipe);
                                let _ = CloseHandle(pipe);
                            }
                            break;
                        } else if msg == "__FOCUS__" || msg.is_empty() {
                            on_external(PipeCommand::FocusWindow);
                        } else {
                            on_external(PipeCommand::OpenPath(PathBuf::from(msg)));
                        }
                        unsafe {
                            let _ = DisconnectNamedPipe(pipe);
                        }
                    }
                    unsafe {
                        let _ = CloseHandle(pipe);
                    }
                }
            })
            .ok();

        Ok(SingleInstanceGuard {
            mutex_raw: h.0 as isize,
        })
    }

    fn send_raw_payload(payload: &str) -> bool {
        let pipe_w = to_wide(PIPE_NAME);
        for _ in 0..8 {
            let h = unsafe {
                CreateFileW(
                    PCWSTR(pipe_w.as_ptr()),
                    FILE_GENERIC_WRITE.0,
                    FILE_SHARE_NONE,
                    None,
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    None,
                )
            };
            if let Ok(file_h) = h {
                let mut written = 0u32;
                let _ = unsafe {
                    WriteFile(file_h, Some(payload.as_bytes()), Some(&mut written), None)
                };
                unsafe {
                    let _ = CloseHandle(file_h);
                }
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        false
    }
}

#[cfg(target_os = "windows")]
pub use win_pipe::{acquire_or_forward, send_quit_to_primary, SingleInstanceGuard};

#[cfg(not(target_os = "windows"))]
pub struct SingleInstanceGuard;

#[cfg(not(target_os = "windows"))]
pub fn send_quit_to_primary() -> bool {
    false
}

#[cfg(not(target_os = "windows"))]
pub fn acquire_or_forward<F>(
    _cli_path: Option<&PathBuf>,
    _on_external: F,
) -> Result<SingleInstanceGuard, ()>
where
    F: Fn(PipeCommand) + Send + 'static,
{
    Ok(SingleInstanceGuard)
}
