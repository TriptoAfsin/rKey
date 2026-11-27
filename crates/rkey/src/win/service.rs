// SPDX-License-Identifier: GPL-3.0-or-later
//! "Run as a Windows service".
//!
//! A service can't catch hotkeys itself: services run in session 0, which has
//! no desktop, so `RegisterHotKey`, typing and moving windows do nothing there.
//! So the rKey service is a supervisor. Windows starts it at boot; whenever
//! someone signs in it starts `rkey.exe` (the daemon) in their session, and
//! every 30 seconds it starts it again if it has stopped. With `--elevated` it
//! starts the daemon with the user's admin rights, so hotkeys also work in
//! admin windows, with no UAC prompt.
//!
//! Installing or removing it needs admin rights once (`rkey service install`).

use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_SERVICE_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_LINKED_TOKEN, TokenLinkedToken};
use windows_sys::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows_sys::Win32::System::RemoteDesktop::{
    ProcessIdToSessionId, WTSGetActiveConsoleSessionId, WTSQueryUserToken,
};
use windows_sys::Win32::System::Services::{
    ChangeServiceConfig2W, ChangeServiceConfigW, CloseServiceHandle, ControlService,
    CreateServiceW, DeleteService, OpenSCManagerW, OpenServiceW, QueryServiceStatus,
    RegisterServiceCtrlHandlerExW, SC_ACTION, SC_ACTION_RESTART, SC_MANAGER_CONNECT,
    SC_MANAGER_CREATE_SERVICE, SERVICE_ACCEPT_SESSIONCHANGE, SERVICE_ACCEPT_SHUTDOWN,
    SERVICE_ACCEPT_STOP, SERVICE_ALL_ACCESS, SERVICE_AUTO_START, SERVICE_CONFIG_DESCRIPTION,
    SERVICE_CONFIG_FAILURE_ACTIONS, SERVICE_CONTROL_INTERROGATE, SERVICE_CONTROL_SESSIONCHANGE,
    SERVICE_CONTROL_SHUTDOWN, SERVICE_CONTROL_STOP, SERVICE_DESCRIPTIONW, SERVICE_ERROR_NORMAL,
    SERVICE_FAILURE_ACTIONSW, SERVICE_NO_CHANGE, SERVICE_QUERY_STATUS, SERVICE_RUNNING,
    SERVICE_START_PENDING, SERVICE_STATUS, SERVICE_STATUS_HANDLE, SERVICE_STOP_PENDING,
    SERVICE_STOPPED, SERVICE_TABLE_ENTRYW, SERVICE_WIN32_OWN_PROCESS, SetServiceStatus,
    StartServiceCtrlDispatcherW, StartServiceW,
};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, CreateEventW, CreateProcessAsUserW,
    PROCESS_INFORMATION, STARTUPINFOW, SetEvent, WaitForSingleObject,
};

use super::{process, wide};

pub const NAME: &str = "rKey";
const DISPLAY: &str = "rKey hotkeys";
const DESCRIPTION: &str = "Starts rKey's hotkeys (rkey.exe) for whoever signs in, and restarts them if they stop. rKey's window is rkey-settings.exe.";
const WTS_SESSION_LOGON: u32 = 5;
const CHECK_EVERY_MS: u32 = 30_000;

static STATUS: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());
static STOP: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());
static ELEVATED: AtomicBool = AtomicBool::new(false);

fn exe() -> String {
    std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_default()
}

// ---------- installing ----------

fn scm(access: u32) -> Result<HANDLE, String> {
    // SAFETY: plain call; the handle is closed by the caller.
    let h = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), access) };
    if h.is_null() {
        Err("Windows didn't let rKey manage services (admin rights needed).".into())
    } else {
        Ok(h)
    }
}

pub fn is_installed() -> bool {
    let Ok(m) = scm(SC_MANAGER_CONNECT) else {
        return false;
    };
    let name = wide(NAME);
    // SAFETY: handles are closed below.
    unsafe {
        let s = OpenServiceW(m, name.as_ptr(), SERVICE_QUERY_STATUS);
        let found = !s.is_null();
        if found {
            CloseServiceHandle(s);
        }
        CloseServiceHandle(m);
        found
    }
}

/// Whether the installed service starts the daemon with admin rights.
pub fn is_elevated() -> bool {
    let key = format!(r"SYSTEM\CurrentControlSet\Services\{NAME}");
    super::registry::get_string(
        windows_sys::Win32::System::Registry::HKEY_LOCAL_MACHINE,
        &key,
        "ImagePath",
    )
    .is_some_and(|p| p.contains("--elevated"))
}

/// Creates (or updates) and starts the service. Needs admin rights.
pub fn install(elevated: bool) -> Result<(), String> {
    let m = scm(SC_MANAGER_CREATE_SERVICE)?;
    let cmd = format!(
        "\"{}\" service run{}",
        exe(),
        if elevated { " --elevated" } else { "" }
    );
    let (name, display, cmd_w) = (wide(NAME), wide(DISPLAY), wide(&cmd));
    // SAFETY: every string outlives its call; handles are closed below.
    unsafe {
        let mut s = CreateServiceW(
            m,
            name.as_ptr(),
            display.as_ptr(),
            SERVICE_ALL_ACCESS,
            SERVICE_WIN32_OWN_PROCESS,
            SERVICE_AUTO_START,
            SERVICE_ERROR_NORMAL,
            cmd_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(), // LocalSystem, which may start programs in users' sessions
            std::ptr::null(),
        );
        if s.is_null() && GetLastError() == ERROR_SERVICE_EXISTS {
            s = OpenServiceW(m, name.as_ptr(), SERVICE_ALL_ACCESS);
            if !s.is_null() {
                ChangeServiceConfigW(
                    s,
                    SERVICE_NO_CHANGE,
                    SERVICE_AUTO_START,
                    SERVICE_NO_CHANGE,
                    cmd_w.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    display.as_ptr(),
                );
                // Restart it so the new setting applies.
                let mut st: SERVICE_STATUS = std::mem::zeroed();
                ControlService(s, SERVICE_CONTROL_STOP, &mut st);
                for _ in 0..50 {
                    QueryServiceStatus(s, &mut st);
                    if st.dwCurrentState == SERVICE_STOPPED {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            }
        }
        if s.is_null() {
            CloseServiceHandle(m);
            return Err("Windows couldn't create the rKey service.".into());
        }
        let mut desc_w = wide(DESCRIPTION);
        let desc = SERVICE_DESCRIPTIONW {
            lpDescription: desc_w.as_mut_ptr(),
        };
        ChangeServiceConfig2W(s, SERVICE_CONFIG_DESCRIPTION, &desc as *const _ as *const _);
        // If the supervisor itself stops unexpectedly, Windows restarts it.
        let mut actions = [
            SC_ACTION {
                Type: SC_ACTION_RESTART,
                Delay: 5_000,
            },
            SC_ACTION {
                Type: SC_ACTION_RESTART,
                Delay: 30_000,
            },
            SC_ACTION {
                Type: SC_ACTION_RESTART,
                Delay: 60_000,
            },
        ];
        let fa = SERVICE_FAILURE_ACTIONSW {
            dwResetPeriod: 86_400,
            lpRebootMsg: std::ptr::null_mut(),
            lpCommand: std::ptr::null_mut(),
            cActions: actions.len() as u32,
            lpsaActions: actions.as_mut_ptr(),
        };
        ChangeServiceConfig2W(
            s,
            SERVICE_CONFIG_FAILURE_ACTIONS,
            &fa as *const _ as *const _,
        );
        StartServiceW(s, 0, std::ptr::null());
        CloseServiceHandle(s);
        CloseServiceHandle(m);
    }
    Ok(())
}

/// Stops and removes the service. Needs admin rights. The running daemon in
/// your session keeps going until you sign out or quit it.
pub fn uninstall() -> Result<(), String> {
    let m = scm(SC_MANAGER_CONNECT)?;
    let name = wide(NAME);
    // SAFETY: handles are checked and closed.
    unsafe {
        let s = OpenServiceW(m, name.as_ptr(), SERVICE_ALL_ACCESS);
        if s.is_null() {
            CloseServiceHandle(m);
            return Ok(());
        }
        let mut st: SERVICE_STATUS = std::mem::zeroed();
        ControlService(s, SERVICE_CONTROL_STOP, &mut st);
        let ok = DeleteService(s) != 0;
        CloseServiceHandle(s);
        CloseServiceHandle(m);
        if ok {
            Ok(())
        } else {
            Err("Windows couldn't remove the rKey service.".into())
        }
    }
}

// ---------- running (inside the service) ----------

fn set_state(state: u32, accept: u32) {
    let h = STATUS.load(Ordering::SeqCst) as SERVICE_STATUS_HANDLE;
    if h.is_null() {
        return;
    }
    let st = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: accept,
        dwWin32ExitCode: 0,
        dwServiceSpecificExitCode: 0,
        dwCheckPoint: 0,
        dwWaitHint: if state == SERVICE_RUNNING || state == SERVICE_STOPPED {
            0
        } else {
            3000
        },
    };
    // SAFETY: h came from RegisterServiceCtrlHandlerExW.
    unsafe { SetServiceStatus(h, &st) };
}

fn daemon_running_in(session: u32) -> bool {
    process::pids_for_exe(&exe()).into_iter().any(|pid| {
        let mut s = u32::MAX;
        // SAFETY: s is a valid out pointer.
        unsafe { ProcessIdToSessionId(pid, &mut s) != 0 && s == session }
    })
}

/// Starts `rkey.exe` (the daemon) in a signed-in user's session, as that user.
fn launch_in(session: u32) {
    if session == 0 || session == u32::MAX || daemon_running_in(session) {
        return;
    }
    // SAFETY: tokens, the environment block and process handles are all
    // released below; strings outlive the calls.
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if WTSQueryUserToken(session, &mut token) == 0 {
            return; // nobody signed in to that session
        }
        let mut use_token = token;
        let mut linked: TOKEN_LINKED_TOKEN = std::mem::zeroed();
        if ELEVATED.load(Ordering::SeqCst) {
            let mut len = 0u32;
            if GetTokenInformation(
                token,
                TokenLinkedToken,
                &mut linked as *mut _ as *mut _,
                std::mem::size_of::<TOKEN_LINKED_TOKEN>() as u32,
                &mut len,
            ) != 0
                && !linked.LinkedToken.is_null()
            {
                use_token = linked.LinkedToken;
            }
        }
        let mut env = std::ptr::null_mut();
        CreateEnvironmentBlock(&mut env, use_token, 0);
        let app = wide(exe());
        let mut cmd = wide(format!("\"{}\"", exe()));
        let mut desktop = wide("winsta0\\default");
        let mut si: STARTUPINFOW = std::mem::zeroed();
        si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        si.lpDesktop = desktop.as_mut_ptr();
        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        let dir = super::exe_dir();
        let dir_w = wide(&dir);
        if CreateProcessAsUserW(
            use_token,
            app.as_ptr(),
            cmd.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            CREATE_UNICODE_ENVIRONMENT | CREATE_NO_WINDOW,
            env,
            dir_w.as_ptr(),
            &si,
            &mut pi,
        ) != 0
        {
            CloseHandle(pi.hThread);
            CloseHandle(pi.hProcess);
        }
        if !env.is_null() {
            DestroyEnvironmentBlock(env);
        }
        if !linked.LinkedToken.is_null() {
            CloseHandle(linked.LinkedToken);
        }
        CloseHandle(token);
    }
}

unsafe extern "system" fn handler(
    control: u32,
    event: u32,
    data: *mut core::ffi::c_void,
    _: *mut core::ffi::c_void,
) -> u32 {
    match control {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => {
            set_state(SERVICE_STOP_PENDING, 0);
            let stop = STOP.load(Ordering::SeqCst);
            if !stop.is_null() {
                // SAFETY: the event lives until the service ends.
                unsafe { SetEvent(stop) };
            }
            0
        }
        SERVICE_CONTROL_SESSIONCHANGE => {
            if event == WTS_SESSION_LOGON && !data.is_null() {
                // SAFETY: for SESSIONCHANGE, data points at a WTSSESSION_NOTIFICATION
                // (cbSize then dwSessionId).
                let session = unsafe { *(data as *const u32).add(1) };
                // Give the new desktop a moment to come up.
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    launch_in(session);
                });
            }
            0
        }
        SERVICE_CONTROL_INTERROGATE => 0,
        _ => 120, // ERROR_CALL_NOT_IMPLEMENTED
    }
}

unsafe extern "system" fn service_main(_argc: u32, _argv: *mut windows_sys::core::PWSTR) {
    let name = wide(NAME);
    // SAFETY: registers this process's control handler; the name outlives the call.
    let h =
        unsafe { RegisterServiceCtrlHandlerExW(name.as_ptr(), Some(handler), std::ptr::null()) };
    STATUS.store(h as *mut _, Ordering::SeqCst);
    set_state(SERVICE_START_PENDING, 0);
    // SAFETY: an unnamed manual-reset event, set by the handler on stop.
    let stop = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
    STOP.store(stop, Ordering::SeqCst);
    set_state(
        SERVICE_RUNNING,
        SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN | SERVICE_ACCEPT_SESSIONCHANGE,
    );
    // SAFETY: trims the pages used while starting; they come back if needed.
    unsafe {
        windows_sys::Win32::System::Threading::SetProcessWorkingSetSize(
            windows_sys::Win32::System::Threading::GetCurrentProcess(),
            usize::MAX,
            usize::MAX,
        )
    };
    loop {
        // SAFETY: plain query.
        launch_in(unsafe { WTSGetActiveConsoleSessionId() });
        // SAFETY: waits on the stop event created above.
        if unsafe { WaitForSingleObject(stop, CHECK_EVERY_MS) } == WAIT_OBJECT_0 {
            break;
        }
    }
    set_state(SERVICE_STOPPED, 0);
}

/// `rkey service run`: what Windows starts. Returns when the service stops.
pub fn run(elevated: bool) -> i32 {
    ELEVATED.store(elevated, Ordering::SeqCst);
    let mut name = wide(NAME);
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: name.as_mut_ptr(),
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW {
            lpServiceName: std::ptr::null_mut(),
            lpServiceProc: None,
        },
    ];
    // SAFETY: the table is null-terminated and lives until the dispatcher returns.
    if unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) } == 0 {
        eprintln!(
            "rkey: \"service run\" is for Windows to start. Use: rkey startup enable --service"
        );
        return 2;
    }
    0
}
