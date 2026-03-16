#![cfg(target_os = "macos")]

use handy_keys::{Hotkey, HotkeyId, HotkeyManager, HotkeyState, Key, KeyboardListener};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tauri::{AppHandle, Runtime};

const RESERVED_SHORTCUTS: &[&str] = &[
    "cmd+q",
    "command+q",
    "cmd+w",
    "command+w",
    "cmd+tab",
    "command+tab",
    "cmd+space",
    "command+space",
    "ctrl+space",
    "cmd+h",
    "command+h",
    "cmd+m",
    "command+m",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutBinding {
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutBackendErrorCode {
    InvalidShortcut,
    ShortcutModifierRequired,
    ReservedShortcut,
    ShortcutInitFailed,
}

impl ShortcutBackendErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidShortcut => "invalid_shortcut",
            Self::ShortcutModifierRequired => "shortcut_modifier_required",
            Self::ReservedShortcut => "reserved_shortcut",
            Self::ShortcutInitFailed => "shortcut_init_failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutBackendError {
    pub code: ShortcutBackendErrorCode,
    pub message: String,
}

impl ShortcutBackendError {
    pub fn new(code: ShortcutBackendErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

pub type ShortcutEventHandler<R> = fn(&AppHandle<R>, ShortcutBinding, bool);

pub struct FnShortcutManager {
    running: Arc<AtomicBool>,
    thread_handle: Option<JoinHandle<()>>,
}

impl FnShortcutManager {
    pub fn start<R: Runtime>(
        app: AppHandle<R>,
        shortcut_bindings: &[(String, ShortcutBinding)],
        event_handler: ShortcutEventHandler<R>,
    ) -> Result<Self, String> {
        if shortcut_bindings.is_empty() {
            return Err("At least one shortcut binding is required.".to_string());
        }

        let manager =
            HotkeyManager::new().map_err(|e| format!("Failed to create hotkey manager: {}", e))?;

        let mut registered_hotkeys: Vec<(HotkeyId, ShortcutBinding)> = Vec::new();

        for (shortcut, binding) in shortcut_bindings {
            let hotkey = shortcut
                .parse::<Hotkey>()
                .map_err(|e| format!("Failed to parse shortcut '{}': {}", shortcut, e))?;

            let hotkey_id = manager
                .register(hotkey)
                .map_err(|e| format!("Failed to register shortcut '{}': {}", shortcut, e))?;

            registered_hotkeys.push((hotkey_id, *binding));
        }

        let running = Arc::new(AtomicBool::new(true));
        let running_clone = running.clone();

        let thread_handle = thread::spawn(move || {
            while running_clone.load(Ordering::SeqCst) {
                while let Some(event) = manager.try_recv() {
                    println!(
                        "event=hotkey_manager_received id={:?} state={:?}",
                        event.id, event.state
                    );
                    let Some((_, binding)) = registered_hotkeys
                        .iter()
                        .find(|(hotkey_id, _)| *hotkey_id == event.id)
                    else {
                        println!("warning=unregistered_hotkey_id received={:?}", event.id);
                        continue;
                    };

                    let is_pressed = event.state == HotkeyState::Pressed;
                    event_handler(&app, *binding, is_pressed);
                }

                thread::sleep(std::time::Duration::from_millis(8));
            }

            for (hotkey_id, _) in registered_hotkeys {
                let _ = manager.unregister(hotkey_id);
            }
        });

        Ok(Self {
            running,
            thread_handle: Some(thread_handle),
        })
    }
}

impl Drop for FnShortcutManager {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(handle) = self.thread_handle.take() {
            let _ = handle.join();
        }
    }
}

pub fn normalize_toggle_shortcut(toggle: &str) -> Result<String, ShortcutBackendError> {
    let toggle_shortcut = normalize_shortcut(toggle, "toggle")?;
    validate_reserved_shortcut(&toggle_shortcut, "toggle")?;

    Ok(toggle_shortcut)
}

pub fn initialize_shortcuts_with_timeout<R: Runtime>(
    app: AppHandle<R>,
    timeout_ms: u64,
    toggle_shortcut: &str,
    event_handler: ShortcutEventHandler<R>,
) -> Result<FnShortcutManager, ShortcutBackendError> {
    let (tx, rx) = std::sync::mpsc::channel();
    let toggle_shortcut_clone = toggle_shortcut.to_string();

    thread::spawn(move || {
        let result = FnShortcutManager::start(
            app,
            &[(toggle_shortcut_clone.clone(), ShortcutBinding::Toggle)],
            event_handler,
        )
        .map_err(|reason| {
            ShortcutBackendError::new(
                ShortcutBackendErrorCode::ShortcutInitFailed,
                format!(
                    "Global shortcut initialization failed for toggle '{}'. Details: {}",
                    toggle_shortcut_clone, reason
                ),
            )
        });
        let _ = tx.send(result);
    });

    match rx.recv_timeout(Duration::from_millis(timeout_ms)) {
        Ok(result) => result,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err(ShortcutBackendError::new(
            ShortcutBackendErrorCode::ShortcutInitFailed,
            format!(
                "Timed out while initializing shortcut '{}' after {}ms",
                toggle_shortcut, timeout_ms
            ),
        )),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err(ShortcutBackendError::new(
            ShortcutBackendErrorCode::ShortcutInitFailed,
            "Shortcut initializer thread disconnected",
        )),
    }
}

pub fn capture_hotkey(timeout: Duration) -> Result<Option<String>, String> {
    let listener = KeyboardListener::new()
        .map_err(|e| format!("Failed to start keyboard capture listener: {}", e))?;
    let mut latest_hotkey: Option<Hotkey> = None;
    let mut saw_key_down = false;

    loop {
        let event = listener
            .recv_timeout(timeout)
            .map_err(|e| format!("Timed out while waiting for shortcut input: {}", e))?;

        if event.is_key_down && event.key == Some(Key::Escape) {
            return Ok(None);
        }

        if event.is_key_down {
            let hotkey = match event.as_hotkey() {
                Ok(parsed) => parsed,
                Err(_) => continue,
            };

            if hotkey.modifiers.is_empty() && hotkey.key.is_none() {
                continue;
            }

            saw_key_down = true;
            latest_hotkey = Some(hotkey);
            continue;
        }

        if !saw_key_down {
            continue;
        }

        if event.modifiers.is_empty() {
            if let Some(recorded) = latest_hotkey {
                return Ok(Some(recorded.to_string()));
            }
        }
    }
}

fn normalize_shortcut(shortcut: &str, label: &str) -> Result<String, ShortcutBackendError> {
    let input = shortcut
        .trim()
        .replace("CommandOrControl", "Command")
        .replace("CmdOrCtrl", "Command");

    let parsed = Hotkey::from_str(&input).map_err(|e| {
        ShortcutBackendError::new(
            ShortcutBackendErrorCode::InvalidShortcut,
            format!("Invalid {} shortcut '{}': {}", label, shortcut.trim(), e),
        )
    })?;

    if parsed.modifiers.is_empty() {
        return Err(ShortcutBackendError::new(
            ShortcutBackendErrorCode::ShortcutModifierRequired,
            format!(
                "{} shortcut '{}' must include at least one modifier key (e.g. Command, Alt, Ctrl, Shift).",
                label,
                shortcut.trim()
            ),
        ));
    }

    Ok(parsed.to_string())
}

fn validate_reserved_shortcut(shortcut: &str, label: &str) -> Result<(), ShortcutBackendError> {
    let normalized = shortcut.to_ascii_lowercase().replace(" ", "");
    if RESERVED_SHORTCUTS
        .iter()
        .any(|&rs| normalized == rs || normalized == rs.replace("command", "cmd"))
    {
        return Err(ShortcutBackendError::new(
            ShortcutBackendErrorCode::ReservedShortcut,
            format!(
                "{} shortcut '{}' is reserved by macOS and cannot be used.",
                label, shortcut
            ),
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_valid_shortcuts() {
        assert_eq!(
            normalize_shortcut("Cmd+Space", "test").unwrap(),
            "Cmd+Space"
        );
        assert_eq!(
            normalize_shortcut("Ctrl+Shift+A", "test").unwrap(),
            "Ctrl+Shift+A"
        );
        assert_eq!(
            normalize_shortcut("  CommandOrControl+Z  ", "test").unwrap(),
            "Cmd+Z"
        );
    }

    #[test]
    fn rejects_missing_modifiers() {
        let err = normalize_shortcut("A", "test").unwrap_err();
        assert_eq!(err.code, ShortcutBackendErrorCode::ShortcutModifierRequired);
        assert!(err.message.contains("at least one modifier"));
    }

    #[test]
    fn rejects_missing_base_key() {
        let err = normalize_shortcut("Cmd+Shift", "test").unwrap_err();
        assert_eq!(err.code, ShortcutBackendErrorCode::InvalidShortcut);
    }

    #[test]
    fn validates_reserved_shortcuts() {
        assert!(validate_reserved_shortcut("Command+T", "test").is_ok());
        assert!(validate_reserved_shortcut("Ctrl+Space", "test").is_err());
        assert!(validate_reserved_shortcut("cmd+q", "test").is_err());
        assert!(validate_reserved_shortcut("command+q", "test").is_err());
        assert!(validate_reserved_shortcut("Command+Space", "test").is_err());
        assert!(validate_reserved_shortcut("Cmd+Tab", "test").is_err());
    }
}
