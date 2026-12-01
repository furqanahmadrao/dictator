//! Pure-Rust stub for `transcribe-cpp` so Dictator stays 100% remote-only
//! with zero C++, CMake, ggml, or Vulkan SDK build dependencies.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub mod sys {
    pub const TRANSCRIBE_EXT_KIND_PARAKEET_VOCABULARY: u32 = 1;
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("not implemented: {0}")]
    NotImplemented(String),
    #[error("model file not found: {0}")]
    ModelFileNotFound(String),
    #[error("model load failed: {0}")]
    ModelLoad(String),
    #[error("out of memory: {0}")]
    OutOfMemory(String),
    #[error("backend error: {0}")]
    Backend(String),
    #[error("unsupported request: {0}")]
    Unsupported(String),
    #[error("ABI struct-size mismatch: {0}")]
    BadStructSize(String),
    #[error("input too long: {0}")]
    InputTooLong(String),
    #[error("input too short: {0}")]
    InputTooShort(String),
    #[error("operation aborted: {message}")]
    Aborted {
        message: String,
        partial: Option<Box<Transcript>>,
    },
    #[error("output truncated: {message}")]
    OutputTruncated {
        message: String,
        partial: Option<Box<Transcript>>,
    },
    #[error("output repetition: {message}")]
    OutputRepetition {
        message: String,
        partial: Option<Box<Transcript>>,
    },
    #[error("{0}")]
    Other(String),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TimestampKind {
    #[default]
    Auto,
    None,
    Segment,
    Word,
    Token,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Backend {
    #[default]
    Auto,
    Cpu,
    Metal,
    Vulkan,
    Cuda,
    Rocm,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum DeviceType {
    #[default]
    Cpu,
    Gpu,
    Igpu,
    Accel,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ExtSlot {
    #[default]
    Run,
    Stream,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Feature {
    #[default]
    ContextPrompt,
    Streaming,
    Timestamps,
    WordTimestamps,
    LanguageDetection,
    Diarization,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Task {
    #[default]
    Transcribe,
    Translate,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Pnc {
    #[default]
    Default,
    Enabled,
    Disabled,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Itn {
    #[default]
    Default,
    Enabled,
    Disabled,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Diarize {
    #[default]
    Disabled,
    Enabled,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CommitPolicy {
    #[default]
    Default,
    Aggressive,
    Conservative,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum StreamState {
    #[default]
    Idle,
    Active,
    Finished,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BackendMask(u32);

impl BackendMask {
    pub fn for_backend(_backend: Backend) -> Self {
        Self(0)
    }

    pub fn all() -> Self {
        Self(0)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Device {
    pub index: Option<usize>,
    pub name: String,
    pub description: String,
    pub kind: String,
    pub device_type: DeviceType,
    pub device_id: Option<String>,
    pub memory_total: u64,
    pub memory_free: u64,
}

#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Transcript {
    pub text: String,
    pub raw_text: String,
    pub language: Option<String>,
    pub timestamp_kind: TimestampKind,
    pub segments: Vec<Segment>,
    pub speaker_segments: Vec<SpeakerSegment>,
    pub words: Vec<Word>,
    pub tokens: Vec<Token>,
    pub timings: Timings,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Segment {
    pub t0_ms: i64,
    pub t1_ms: i64,
    pub first_word: i32,
    pub n_words: i32,
    pub first_token: i32,
    pub n_tokens: i32,
    pub text: String,
    pub speaker_id: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpeakerSegment {
    pub t0_ms: i64,
    pub t1_ms: i64,
    pub speaker_id: i32,
    pub p: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Word {
    pub t0_ms: i64,
    pub t1_ms: i64,
    pub seg_index: i32,
    pub first_token: i32,
    pub n_tokens: i32,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Token {
    pub id: i32,
    pub t0_ms: i64,
    pub t1_ms: i64,
    pub text: String,
    pub p: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timings {
    pub load_ms: f64,
    pub encode_ms: f64,
    pub decode_ms: f64,
    pub total_ms: f64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Capabilities {
    pub native_sample_rate: i32,
    pub languages: Vec<String>,
    pub translate_target_languages: Vec<String>,
    pub max_timestamp_kind: TimestampKind,
    pub supports_language_detect: bool,
    pub supports_translate: bool,
    pub supports_streaming: bool,
    pub supports_spec_decode: bool,
    pub max_audio_ms: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ModelOptions {
    pub backend: Backend,
    pub device: Option<Device>,
    pub use_gpu: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SessionOptions {
    pub n_threads: i32,
    pub use_gpu: bool,
    pub keep_residency_ms: u64,
}

#[derive(Clone, Debug, Default)]
pub struct ParakeetVocabularyOptions {
    pub boost: Option<f32>,
    pub sounds_like: Vec<(usize, String)>,
    pub contextual_terms: Vec<usize>,
}

#[derive(Clone, Debug)]
pub enum RunExtension {
    ParakeetVocabulary(ParakeetVocabularyOptions),
    Whisper(WhisperRunOptions),
}

#[derive(Clone, Debug, Default)]
pub struct WhisperRunOptions {
    pub beam_size: i32,
    pub temperature: f32,
}

#[derive(Clone, Debug, Default)]
pub struct RunOptions {
    pub task: Task,
    pub timestamps: TimestampKind,
    pub pnc: Pnc,
    pub itn: Itn,
    pub diarize: Diarize,
    pub language: Option<String>,
    pub target_language: Option<String>,
    pub keep_special_tags: bool,
    pub spec_k_drafts: i32,
    pub family: Option<RunExtension>,
    pub vocabulary: Vec<String>,
    pub prompt: Option<String>,
    pub prefix: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ParakeetBufferedStreamOptions {
    pub left_ms: Option<i32>,
    pub chunk_ms: Option<i32>,
    pub right_ms: Option<i32>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum StreamExtension {
    ParakeetBuffered(ParakeetBufferedStreamOptions),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StreamOptions {
    pub chunk_ms: i32,
    pub step_ms: i32,
    pub commit_policy: CommitPolicy,
    pub family: Option<StreamExtension>,
}

#[derive(Clone, Debug, Default)]
pub struct StreamText {
    pub committed: String,
    pub tentative: String,
    pub full: String,
}

#[derive(Clone, Debug, Default)]
pub struct StreamUpdate {
    pub text: StreamText,
    pub state: StreamState,
}

#[derive(Clone, Debug, Default)]
pub struct VadOptions {
    pub threshold: f64,
    pub min_speech_ms: i32,
    pub min_silence_ms: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VadSegment {
    pub start_sample: i64,
    pub end_sample: i64,
}

#[derive(Clone, Debug, Default)]
pub struct VadResult {
    pub segments: Vec<VadSegment>,
}

#[derive(Debug)]
pub struct Model;

impl Model {
    pub fn load(_path: impl AsRef<Path>) -> Result<Self> {
        Err(Error::Backend(
            "Local models are disabled in Dictator; configure a remote speech provider.".into(),
        ))
    }

    pub fn load_with(_path: impl AsRef<Path>, _options: &ModelOptions) -> Result<Self> {
        Err(Error::Backend(
            "Local models are disabled in Dictator; configure a remote speech provider.".into(),
        ))
    }

    pub fn session(&self) -> Result<Session> {
        Err(Error::Backend(
            "Local models are disabled in Dictator.".into(),
        ))
    }

    pub fn session_with(&self, _options: &SessionOptions) -> Result<Session> {
        Err(Error::Backend(
            "Local models are disabled in Dictator.".into(),
        ))
    }

    pub fn vad_session(&self) -> Result<VadSession> {
        Err(Error::Backend("Local VAD is disabled in Dictator.".into()))
    }

    pub fn capabilities(&self) -> Result<Capabilities> {
        Ok(Capabilities::default())
    }

    pub fn arch(&self) -> String {
        String::new()
    }

    pub fn variant(&self) -> String {
        String::new()
    }

    pub fn supports(&self, _feature: Feature) -> bool {
        false
    }

    pub fn accepts_ext(&self, _slot: ExtSlot, _kind: u32) -> bool {
        false
    }

    pub fn device(&self) -> Result<Device> {
        Ok(Device::default())
    }
}

#[derive(Debug)]
pub struct Session;

impl Drop for Session {
    fn drop(&mut self) {}
}

impl Session {
    pub fn set_cancel_token(&mut self, _token: &CancelToken) {}

    pub fn run(&mut self, _pcm: &[f32], _options: &RunOptions) -> Result<Transcript> {
        Err(Error::Backend(
            "Local models are disabled in Dictator.".into(),
        ))
    }

    pub fn stream(
        &mut self,
        _options: &RunOptions,
        _stream_options: &StreamOptions,
    ) -> Result<Stream<'_>> {
        Err(Error::Backend(
            "Local streaming is disabled in Dictator.".into(),
        ))
    }
}

#[derive(Debug)]
pub struct Stream<'a> {
    _marker: std::marker::PhantomData<&'a mut Session>,
}

impl Stream<'_> {
    pub fn feed(&mut self, _pcm: &[f32]) -> Result<StreamUpdate> {
        Err(Error::Backend(
            "Local streaming is disabled in Dictator.".into(),
        ))
    }

    pub fn finalize(&mut self) -> Result<StreamUpdate> {
        Err(Error::Backend(
            "Local streaming is disabled in Dictator.".into(),
        ))
    }

    pub fn text(&self) -> StreamText {
        StreamText::default()
    }

    pub fn snapshot(&self) -> Transcript {
        Transcript::default()
    }
}

#[derive(Debug)]
pub struct VadSession;

impl VadSession {
    pub fn set_cancel_token(&mut self, _token: &CancelToken) {}

    pub fn run(&mut self, _pcm: &[f32], _options: &VadOptions) -> Result<VadResult> {
        Ok(VadResult::default())
    }
}

pub fn init_logging() {}

pub fn disable_logging() {}

pub fn init_backends_default() -> Result<()> {
    Ok(())
}

pub fn init_backends_with(_dir: Option<&Path>, _mask: BackendMask) -> Result<()> {
    Ok(())
}

pub fn devices() -> Vec<Device> {
    Vec::new()
}

pub fn backend_available(_backend: Backend) -> bool {
    false
}
