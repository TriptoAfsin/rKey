// SPDX-License-Identifier: GPL-3.0-or-later
//! How rKey starts with Windows. Only one of these is ever set up:
//!
//! - **On:** the `Run` registry value. No admin rights needed.
//! - **Elevated:** a Task Scheduler task that starts rKey with admin rights at
//!   sign-in, so hotkeys also work in admin windows. Asks for admin once.
//! - **Service:** the rKey Windows service (service.rs), which starts rKey in
//!   whoever signs in and restarts it if it stops. Optionally with admin
//!   rights. Asks for admin once.
//!
//! The hotkeys themselves always run in your session: a service on its own
//! can't see the keyboard (services run in session 0, with no desktop).

use std::os::windows::process::CommandExt;
use std::process::Command;

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Registry::HKEY_CURRENT_USER;
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

use super::{registry, service, wide};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "rKey";
const TASK_NAME: &str = r"rKey\rKey";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Startup {
    Off,
    On,
    Elevated,
    Service,
    ServiceElevated,
    /// The Store package's startup task, which Windows manages.
    Store,
}

impl Startup {
    pub fn as_str(self) -> &'static str {
        match self {
            Startup::Off => "off",
            Startup::On => "on",
            Startup::Elevated => "elevated",
            Startup::Service => "service",
            Startup::ServiceElevated => "service-elevated",
            Startup::Store => "store",
        }
    }
    pub fn describe(self) -> &'static str {
        match self {
            Startup::Off => "rKey doesn't start with Windows.",
            Startup::On => "rKey starts when you sign in.",
            Startup::Elevated => {
                "rKey starts when you sign in, with admin rights (Task Scheduler)."
            }
            Startup::Service => "The rKey Windows service starts rKey for whoever signs in.",
            Startup::Store => "Windows manages it: Settings > Apps > Startup > rKey hotkeys.",
            Startup::ServiceElevated => {
                "The rKey Windows service starts rKey for whoever signs in, with admin rights."
            }
        }
    }
}

fn exe() -> String {
    std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_default()
}

fn task_exists() -> bool {
    Command::new("schtasks.exe")
        .args(["/Query", "/TN", TASK_NAME])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|o| o.status.success())
}

pub fn status() -> Startup {
    if super::packaged() {
        return Startup::Store;
    }
    if service::is_installed() {
        if service::is_elevated() {
            Startup::ServiceElevated
        } else {
            Startup::Service
        }
    } else if task_exists() {
        Startup::Elevated
    } else if registry::get_string(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE).is_some() {
        Startup::On
    } else {
        Startup::Off
    }
}

/// Runs a program with admin rights (Windows asks first) and waits for it.
fn run_elevated(file: &str, params: &str) -> Result<(), String> {
    let (verb, file_w, params_w) = (wide("runas"), wide(file), wide(params));
    // SAFETY: the strings outlive the call; the process handle is waited on and closed.
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file_w.as_ptr();
        info.lpParameters = params_w.as_ptr();
        info.nShow = SW_HIDE;
        if ShellExecuteExW(&mut info) == 0 {
            return Err("Windows didn't give rKey admin rights, so nothing changed.".into());
        }
        if info.hProcess.is_null() {
            return Ok(());
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 1u32;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        if code == 0 {
            Ok(())
        } else {
            Err(format!(
                "That step stopped with code {code}, so nothing changed."
            ))
        }
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn task_xml(exe: &str, user: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.4" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Starts rKey's hotkeys when you sign in, with admin rights so they also work in admin windows.</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <RestartOnFailure><Interval>PT1M</Interval><Count>3</Count></RestartOnFailure>
    <Priority>5</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command></Exec></Actions>
</Task>
"#,
        user = xml_escape(user),
        exe = xml_escape(exe),
    )
}

fn current_user() -> String {
    let domain = std::env::var("USERDOMAIN").unwrap_or_default();
    let user = std::env::var("USERNAME").unwrap_or_default();
    if domain.is_empty() {
        user
    } else {
        format!("{domain}\\{user}")
    }
}

/// Sets up one way of starting, and removes the others. Anything that needs
/// admin rights happens in one elevated `rkey.exe startup apply <mode>`, so
/// Windows asks at most once.
pub fn set(mode: Startup) -> Result<Startup, String> {
    if super::packaged() || mode == Startup::Store {
        return Err("In the Microsoft Store version, Windows manages this: Settings > Apps > Startup > rKey hotkeys.".into());
    }
    let needs_admin = matches!(
        mode,
        Startup::Elevated | Startup::Service | Startup::ServiceElevated
    ) || service::is_installed()
        || task_exists();
    if needs_admin {
        run_elevated(&exe(), &format!("startup apply {}", mode.as_str()))?;
    } else {
        apply(mode)?;
    }
    Ok(status())
}

/// Does the work of `set`. Runs elevated when admin rights are involved.
pub fn apply(mode: Startup) -> Result<(), String> {
    if mode == Startup::Store {
        return Err("Windows manages the Store version's startup.".into());
    }
    let exe = exe();
    // Remove whatever isn't wanted.
    if !matches!(mode, Startup::Service | Startup::ServiceElevated) && service::is_installed() {
        service::uninstall()?;
    }
    if mode != Startup::Elevated && task_exists() {
        let _ = Command::new("schtasks.exe")
            .args(["/Delete", "/TN", TASK_NAME, "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    if mode != Startup::On {
        registry::delete_value(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE);
    }
    // Set up the one that is.
    match mode {
        Startup::Off => Ok(()),
        Startup::On => {
            if registry::set_string(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, &format!("\"{exe}\"")) {
                Ok(())
            } else {
                Err("Windows didn't let rKey add itself to start-up.".into())
            }
        }
        Startup::Elevated => {
            let xml = task_xml(&exe, &current_user());
            let path = std::env::temp_dir().join("rkey-task.xml");
            // Task Scheduler wants UTF-16 with a byte-order mark for this header.
            let mut bytes = vec![0xFF, 0xFE];
            bytes.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
            std::fs::write(&path, bytes)
                .map_err(|e| format!("couldn't write the task file: {e}"))?;
            let ok = Command::new("schtasks.exe")
                .args(["/Create", "/TN", TASK_NAME, "/XML"])
                .arg(&path)
                .arg("/F")
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .is_ok_and(|o| o.status.success());
            let _ = std::fs::remove_file(&path);
            if ok {
                Ok(())
            } else {
                Err("Task Scheduler didn't create rKey's task.".into())
            }
        }
        Startup::Service => service::install(false),
        Startup::ServiceElevated => service::install(true),
        Startup::Store => Ok(()),
    }
}

pub fn parse(s: &str) -> Option<Startup> {
    Some(match s {
        "off" => Startup::Off,
        "on" => Startup::On,
        "elevated" => Startup::Elevated,
        "service" => Startup::Service,
        "service-elevated" => Startup::ServiceElevated,
        _ => return None,
    })
}
