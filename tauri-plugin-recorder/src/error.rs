use serde::Serialize;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[cfg(mobile)]
    #[error(transparent)]
    PluginInvoke(#[from] tauri::plugin::mobile::PluginInvokeError),

    /// Error codes defined in the plugin specification.
    #[error("{message}")]
    Plugin {
        code: String,
        message: String,
        retryable: bool,
        details: Option<serde_json::Value>,
    },
}

impl Serialize for Error {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            Error::Plugin {
                code,
                message,
                retryable,
                details,
            } => {
                #[derive(Serialize)]
                struct ErrorPayload<'a> {
                    code: &'a str,
                    message: &'a str,
                    retryable: bool,
                    #[serde(skip_serializing_if = "Option::is_none")]
                    details: &'a Option<serde_json::Value>,
                }
                let payload = ErrorPayload {
                    code,
                    message,
                    retryable: *retryable,
                    details,
                };
                payload.serialize(serializer)
            }
            _ => {
                // Fallback for IO/Invoke errors that aren't explicitly typed plugin errors
                #[derive(Serialize)]
                struct ErrorPayload<'a> {
                    code: &'a str,
                    message: &'a str,
                    retryable: bool,
                }
                let payload = ErrorPayload {
                    code: "internal_error",
                    message: &self.to_string(),
                    retryable: false,
                };
                payload.serialize(serializer)
            }
        }
    }
}

// Helpers to quickly create specific errors
impl Error {
    pub fn new(code: impl Into<String>, message: impl Into<String>, retryable: bool) -> Self {
        Self::Plugin {
            code: code.into(),
            message: message.into(),
            retryable,
            details: None,
        }
    }

    pub fn config_invalid(msg: impl Into<String>) -> Self {
        Self::new("plugin_config_invalid", msg, false)
    }

    pub fn invalid_transition(msg: impl Into<String>) -> Self {
        Self::new("invalid_transition", msg, false)
    }

    pub fn destination_invalid(msg: impl Into<String>) -> Self {
        Self::new("output_destination_invalid", msg, false)
    }
}
