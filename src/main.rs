use std::{
    fs::OpenOptions,
    io::Write,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use windows::{
    core::{w, PCWSTR, PWSTR, Result},
    Win32::{
        Foundation::{NO_ERROR},
        System::Services::{
            RegisterServiceCtrlHandlerExW, SetServiceStatus, StartServiceCtrlDispatcherW,
            SERVICE_ACCEPT_STOP, SERVICE_CONTROL_STOP, SERVICE_RUNNING, SERVICE_STATUS,
            SERVICE_TABLE_ENTRYW, SERVICE_WIN32_OWN_PROCESS, SERVICE_STOPPED,
        },
    },
};

//
// Global flag to indicate when the service should stop.
//
static SERVICE_SHOULD_STOP: AtomicBool = AtomicBool::new(false);

//
// The service control handler – when a stop command is received, we set our flag.
//
unsafe extern "system" fn service_control_handler(
    control: u32,
    _event_type: u32,
    _event_data: *mut std::ffi::c_void,
    _context: *mut std::ffi::c_void,
) -> u32 {
    if control == SERVICE_CONTROL_STOP {
        SERVICE_SHOULD_STOP.store(true, Ordering::SeqCst);
    }
    NO_ERROR.0
}

//
// The main function called by the Service Control Manager.
//
#[no_mangle]
unsafe extern "system" fn service_main(_argc: u32, _argv: *mut PWSTR) {
    // Create an immutable wide string pointer (PCWSTR) for the service name.
    let service_name_pc: PCWSTR = w!("SuperSimpleRustService");

    // Register the control handler.
    let service_status_handle = RegisterServiceCtrlHandlerExW(
        service_name_pc,
        Some(service_control_handler),
        None,
    )
    .expect("Failed to register service control handler");

    // Report that the service is running.
    let mut status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: SERVICE_RUNNING,
        dwControlsAccepted: SERVICE_ACCEPT_STOP,
        dwWin32ExitCode: NO_ERROR.0,
        dwServiceSpecificExitCode: 0,
        dwCheckPoint: 0,
        dwWaitHint: 0,
    };
    SetServiceStatus(service_status_handle, &status);

    //
    // Main loop: every minute, write a line to a log file.
    //
    while !SERVICE_SHOULD_STOP.load(Ordering::SeqCst) {
        // Sleep in one‑second increments for 60 seconds so we can check the stop flag.
        for _ in 0..60 {
            if SERVICE_SHOULD_STOP.load(Ordering::SeqCst) {
                break;
            }
            thread::sleep(Duration::from_secs(1));
        }
        if SERVICE_SHOULD_STOP.load(Ordering::SeqCst) {
            break;
        }

        // Get the current time (as seconds since the Unix epoch).
        let now = SystemTime::now();
        let timestamp = now
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::from_secs(0))
            .as_secs();

        // Create the log line.
        let log_line = format!("Service is running. Timestamp: {}\r\n", timestamp);

        // Define the path for the log file.
        let file_path = "C:\\Windows\\Temp\\service.log";
        // Open the file in append mode (create it if it doesn't exist) and write the log line.
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(file_path) {
            let _ = file.write_all(log_line.as_bytes());
        }
    }

    // Report that the service has stopped.
    status.dwCurrentState = SERVICE_STOPPED;
    SetServiceStatus(service_status_handle, &status);
}

//
// The entry point when running as a service.
//
fn main() -> Result<()> {
    // For the service table, the service name must be provided as a mutable wide string pointer.
    let service_name_pc: PCWSTR = w!("SuperSimpleRustService");
    let service_name_pw: PWSTR = PWSTR(service_name_pc.0 as *mut _);

    let mut service_table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: service_name_pw,
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW {
            // The service table must be null-terminated.
            lpServiceName: PWSTR::null(),
            lpServiceProc: None,
        },
    ];

    unsafe {
        StartServiceCtrlDispatcherW(service_table.as_mut_ptr()).ok()?;
    }
    Ok(())
}
