// SPDX-License-Identifier: GPL-3.0-or-later
//! Starting at sign-in. A Windows service can't do this job: services run in
//! session 0 with no desktop, where hotkeys, typing and moving windows do
//! nothing. So rKey uses one of two things (AGENTS.md, "Start at sign-in"):
//!
//! - the `Run` registry value, which needs no admin rights, or
//! - a Task Scheduler task that runs rKey with admin rights at sign-in, so it
//!   can also type into and move admin windows. Making it asks for admin once.

use std::os::windows::process::CommandExt;
use std::process::Command;

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Registry::HKEY_CURRENT_USER;
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

use super::{registry, wide};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "rKey";
const TASK_NAME: &str = r"rKey\rKey";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Startup {
    Off,
    /// The Run value.
    On,
    /// The Task Scheduler task, with admin rights.
    Elevated,
}

impl Startup {
    pub fn as_str(self) -> &'static str {
        match self {
            Startup::Off => "off",
            Startup::On => "on",
            Startup::Elevated => "elevated",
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
    if task_exists() {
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
            Err(format!("Task Scheduler stopped with code {code}."))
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

pub fn enable(elevated: bool) -> Result<Startup, String> {
    let exe = exe();
    if elevated {
        let xml = task_xml(&exe, &current_user());
        let path = std::env::temp_dir().join("rkey-task.xml");
        // Task Scheduler wants UTF-16 with a byte-order mark for this header.
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
        std::fs::write(&path, bytes).map_err(|e| format!("couldn't write the task file: {e}"))?;
        let params = format!("/Create /TN \"{TASK_NAME}\" /XML \"{}\" /F", path.display());
        let result = run_elevated("schtasks.exe", &params);
        let _ = std::fs::remove_file(&path);
        result?;
        registry::delete_value(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE);
        Ok(Startup::Elevated)
    } else {
        if task_exists() {
            run_elevated("schtasks.exe", &format!("/Delete /TN \"{TASK_NAME}\" /F"))?;
        }
        if registry::set_string(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, &format!("\"{exe}\"")) {
            Ok(Startup::On)
        } else {
            Err("Windows didn't let rKey add itself to start-up.".into())
        }
    }
}

pub fn disable() -> Result<Startup, String> {
    registry::delete_value(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE);
    if task_exists() {
        run_elevated("schtasks.exe", &format!("/Delete /TN \"{TASK_NAME}\" /F"))?;
    }
    Ok(Startup::Off)
}
