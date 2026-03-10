use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use hound::{SampleFormat as WavSampleFormat, WavSpec, WavWriter};
use std::path::Path;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

const CAPTURE_START_TIMEOUT_MS: u64 = 3_000;
const CAPTURE_STOP_TIMEOUT_MS: u64 = 3_000;

#[derive(Debug, Clone)]
pub struct CapturedAudio {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CaptureLifecycleState {
    Idle,
    Recording,
    Stopping,
    Completed,
    Failed,
}

#[derive(Debug, thiserror::Error)]
pub enum CaptureEngineError {
    #[error("Invalid capture lifecycle transition: {from:?} -> {to:?}")]
    InvalidTransition {
        from: String,
        to: String,
    },
    #[error("No default input device is available")]
    MissingInputDevice,
    #[error("Failed to read default input stream config: {0}")]
    InputConfigRead(String),
    #[error("Failed to build input stream: {0}")]
    InputStreamBuild(String),
    #[error("Unsupported input sample format for recorder: {0:?}")]
    UnsupportedSampleFormat(SampleFormat),
    #[error("Failed to start microphone stream: {0}")]
    StreamStart(String),
    #[error("Audio sample sink lock poisoned")]
    SinkLockPoisoned,
    #[error("Capture worker channel send failed: {0}")]
    WorkerSend(String),
    #[error("Capture worker channel receive failed: {0}")]
    WorkerReceive(String),
    #[error("Capture operation timed out")]
    OperationTimeout,
    #[error("Failed to create WAV file at {path}: {reason}")]
    WavCreateFailed { path: String, reason: String },
    #[error("Failed to write WAV sample: {0}")]
    WavSampleWriteFailed(String),
    #[error("Failed to finalize WAV file: {0}")]
    WavFinalizeFailed(String),
}

struct AudioCapture {
    stream: Option<Stream>,
    sink: Arc<Mutex<Vec<f32>>>,
    sample_rate: u32,
    state: CaptureLifecycleState,
}

impl AudioCapture {
    fn new() -> Self {
        Self {
            stream: None,
            sink: Arc::new(Mutex::new(Vec::new())),
            sample_rate: 16_000,
            state: CaptureLifecycleState::Idle,
        }
    }

    fn start(&mut self) -> Result<(), CaptureEngineError> {
        transition_state(&mut self.state, CaptureLifecycleState::Recording)?;

        let host = cpal::default_host();
        let device = host.default_input_device().ok_or_else(|| {
            self.state = CaptureLifecycleState::Failed;
            CaptureEngineError::MissingInputDevice
        })?;

        let default_config = device.default_input_config().map_err(|err| {
            self.state = CaptureLifecycleState::Failed;
            CaptureEngineError::InputConfigRead(err.to_string())
        })?;

        let sample_format = default_config.sample_format();
        let config: cpal::StreamConfig = default_config.clone().into();
        let channels = usize::from(config.channels);

        let sink = Arc::new(Mutex::new(Vec::new()));
        self.sink = sink.clone();
        self.sample_rate = config.sample_rate.0;

        let err_fn = |err| {
            eprintln!("event=audio_stream_error error={}", err);
        };

        let stream = match sample_format {
            SampleFormat::F32 => {
                let sink = sink.clone();
                device
                    .build_input_stream(
                        &config,
                        move |data: &[f32], _| push_f32_mono(data, channels, &sink),
                        err_fn,
                        None,
                    )
                    .map_err(|e| CaptureEngineError::InputStreamBuild(e.to_string()))?
            }
            SampleFormat::I16 => {
                let sink = sink.clone();
                device
                    .build_input_stream(
                        &config,
                        move |data: &[i16], _| push_i16_mono(data, channels, &sink),
                        err_fn,
                        None,
                    )
                    .map_err(|e| CaptureEngineError::InputStreamBuild(e.to_string()))?
            }
            SampleFormat::U16 => {
                let sink = sink.clone();
                device
                    .build_input_stream(
                        &config,
                        move |data: &[u16], _| push_u16_mono(data, channels, &sink),
                        err_fn,
                        None,
                    )
                    .map_err(|e| CaptureEngineError::InputStreamBuild(e.to_string()))?
            }
            other => return Err(CaptureEngineError::UnsupportedSampleFormat(other)),
        };

        stream.play().map_err(|e| {
            self.state = CaptureLifecycleState::Failed;
            CaptureEngineError::StreamStart(e.to_string())
        })?;

        self.stream = Some(stream);
        Ok(())
    }

    fn stop(&mut self) -> Result<CapturedAudio, CaptureEngineError> {
        transition_state(&mut self.state, CaptureLifecycleState::Stopping)?;

        let Some(stream) = self.stream.take() else {
            self.state = CaptureLifecycleState::Failed;
            return Err(CaptureEngineError::InvalidTransition {
                from: "stopping".to_string(),
                to: "completed".to_string(),
            });
        };

        drop(stream);

        let mut guard = self.sink.lock().map_err(|_| {
            self.state = CaptureLifecycleState::Failed;
            CaptureEngineError::SinkLockPoisoned
        })?;
        let samples = std::mem::take(&mut *guard);

        self.state = CaptureLifecycleState::Completed;
        Ok(CapturedAudio {
            samples,
            sample_rate: self.sample_rate,
        })
    }
}

enum AudioCommand {
    Start {
        response: mpsc::Sender<Result<(), CaptureEngineError>>,
    },
    Stop {
        response: mpsc::Sender<Result<CapturedAudio, CaptureEngineError>>,
    },
    Shutdown,
}

pub struct AudioWorker {
    tx: mpsc::Sender<AudioCommand>,
    handle: Option<thread::JoinHandle<()>>,
}

impl AudioWorker {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<AudioCommand>();

        let handle = thread::spawn(move || {
            let mut capture = AudioCapture::new();

            while let Ok(command) = rx.recv() {
                match command {
                    AudioCommand::Start { response } => {
                        let _ = response.send(capture.start());
                    }
                    AudioCommand::Stop { response } => {
                        let _ = response.send(capture.stop());
                    }
                    AudioCommand::Shutdown => break,
                }
            }
        });

        Self {
            tx,
            handle: Some(handle),
        }
    }

    pub fn start(&self) -> Result<(), CaptureEngineError> {
        let (response_tx, response_rx) = mpsc::channel();
        self.tx
            .send(AudioCommand::Start {
                response: response_tx,
            })
            .map_err(|e| CaptureEngineError::WorkerSend(e.to_string()))?;

        response_rx
            .recv_timeout(Duration::from_millis(CAPTURE_START_TIMEOUT_MS))
            .map_err(|e| match e {
                mpsc::RecvTimeoutError::Timeout => CaptureEngineError::OperationTimeout,
                mpsc::RecvTimeoutError::Disconnected => {
                    CaptureEngineError::WorkerReceive("worker disconnected".to_string())
                }
            })?
    }

    pub fn stop(&self) -> Result<CapturedAudio, CaptureEngineError> {
        let (response_tx, response_rx) = mpsc::channel();
        self.tx
            .send(AudioCommand::Stop {
                response: response_tx,
            })
            .map_err(|e| CaptureEngineError::WorkerSend(e.to_string()))?;

        response_rx
            .recv_timeout(Duration::from_millis(CAPTURE_STOP_TIMEOUT_MS))
            .map_err(|e| match e {
                mpsc::RecvTimeoutError::Timeout => CaptureEngineError::OperationTimeout,
                mpsc::RecvTimeoutError::Disconnected => {
                    CaptureEngineError::WorkerReceive("worker disconnected".to_string())
                }
            })?
    }
}

impl Drop for AudioWorker {
    fn drop(&mut self) {
        let _ = self.tx.send(AudioCommand::Shutdown);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

pub fn finalize_recording_wav(path: &Path, audio: &CapturedAudio) -> Result<(), CaptureEngineError> {
    let spec = WavSpec {
        channels: 1,
        sample_rate: audio.sample_rate,
        bits_per_sample: 16,
        sample_format: WavSampleFormat::Int,
    };

    let mut writer =
        WavWriter::create(path, spec).map_err(|err| CaptureEngineError::WavCreateFailed {
            path: path.display().to_string(),
            reason: err.to_string(),
        })?;

    for sample in &audio.samples {
        let clamped = sample.clamp(-1.0, 1.0);
        let i16_sample = (clamped * i16::MAX as f32) as i16;
        writer
            .write_sample(i16_sample)
            .map_err(|err| CaptureEngineError::WavSampleWriteFailed(err.to_string()))?;
    }

    writer
        .finalize()
        .map_err(|err| CaptureEngineError::WavFinalizeFailed(err.to_string()))?;

    Ok(())
}

fn push_f32_mono(data: &[f32], channels: usize, sink: &Arc<Mutex<Vec<f32>>>) {
    if channels == 0 {
        return;
    }
    if let Ok(mut guard) = sink.lock() {
        for frame in data.chunks(channels) {
            let avg = frame.iter().copied().sum::<f32>() / frame.len() as f32;
            guard.push(avg);
        }
    }
}

fn push_i16_mono(data: &[i16], channels: usize, sink: &Arc<Mutex<Vec<f32>>>) {
    if channels == 0 {
        return;
    }
    if let Ok(mut guard) = sink.lock() {
        for frame in data.chunks(channels) {
            let mut sum = 0.0_f32;
            for sample in frame {
                sum += *sample as f32 / i16::MAX as f32;
            }
            guard.push(sum / frame.len() as f32);
        }
    }
}

fn push_u16_mono(data: &[u16], channels: usize, sink: &Arc<Mutex<Vec<f32>>>) {
    if channels == 0 {
        return;
    }
    if let Ok(mut guard) = sink.lock() {
        for frame in data.chunks(channels) {
            let mut sum = 0.0_f32;
            for sample in frame {
                let centered = (*sample as f32 / u16::MAX as f32) * 2.0 - 1.0;
                sum += centered;
            }
            guard.push(sum / frame.len() as f32);
        }
    }
}

fn transition_state(
    state: &mut CaptureLifecycleState,
    target: CaptureLifecycleState,
) -> Result<(), CaptureEngineError> {
    if is_valid_transition(*state, target) {
        *state = target;
        Ok(())
    } else {
        Err(CaptureEngineError::InvalidTransition {
            from: format!("{:?}", *state),
            to: format!("{:?}", target),
        })
    }
}

fn is_valid_transition(from: CaptureLifecycleState, to: CaptureLifecycleState) -> bool {
    matches!(
        (from, to),
        (CaptureLifecycleState::Idle, CaptureLifecycleState::Recording)
            | (CaptureLifecycleState::Recording, CaptureLifecycleState::Stopping)
            | (CaptureLifecycleState::Stopping, CaptureLifecycleState::Completed)
            | (CaptureLifecycleState::Failed, CaptureLifecycleState::Recording)
            | (CaptureLifecycleState::Completed, CaptureLifecycleState::Recording)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle_rejects_invalid_transition() {
        let mut state = CaptureLifecycleState::Idle;
        let result = transition_state(&mut state, CaptureLifecycleState::Completed);
        assert!(result.is_err());
        assert_eq!(state, CaptureLifecycleState::Idle);
    }
}
