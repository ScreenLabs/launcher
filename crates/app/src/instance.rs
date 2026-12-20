//! Marks the running launcher so the Windows installer can tell it is open.

/// Named mutex held for the whole life of the process. The installer script
/// (`installer/screen-launcher.iss`, `AppMutex=`) refuses to install or
/// uninstall while it exists.
pub const MUTEX_NAME: &str = "ScreenLauncher-28030F96-B752-48DC-9001-958A40A14F80";

/// Keeps the mutex until the process exits: the handle is never closed on purpose.
/// A failure is logged and never stops the launcher.
#[cfg(windows)]
pub fn hold() {
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::core::HSTRING;

    match unsafe { CreateMutexW(None, false, &HSTRING::from(MUTEX_NAME)) } {
        Ok(_handle) => {},
        Err(error) => log::warn!("não foi possível marcar o launcher como aberto: {error}"),
    }
}

#[cfg(not(windows))]
pub fn hold() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installer_script_names_the_same_mutex() {
        let script = include_str!("../../../installer/screen-launcher.iss");
        let wanted = format!("AppMutex={MUTEX_NAME}");
        assert!(
            script.lines().any(|line| line.trim() == wanted),
            "installer/screen-launcher.iss must contain the line `{wanted}`"
        );
    }

    #[cfg(windows)]
    #[test]
    fn hold_makes_the_mutex_openable_by_name() {
        use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
        use windows::core::HSTRING;

        hold();
        let opened = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &HSTRING::from(MUTEX_NAME)) };
        assert!(opened.is_ok(), "OpenMutexW failed: {opened:?}");
    }
}
