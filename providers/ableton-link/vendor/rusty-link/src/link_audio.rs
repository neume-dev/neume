//! Safe ownership and lifetime wrappers for Ableton Link Audio.

use std::error::Error;
use std::ffi::{CStr, CString, c_char, c_void};
use std::fmt;
use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::NonNull;
use std::rc::Rc;

#[allow(clippy::wildcard_imports)]
use crate::rust_bindings::*;
use crate::{AblLink, SessionState};

macro_rules! audio_id {
    ($name:ident, $raw:ident, $description:literal) => {
        #[doc = $description]
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name([u8; 8]);

        impl $name {
            /// Construct an identity from its exact network bytes.
            pub const fn from_bytes(bytes: [u8; 8]) -> Self {
                Self(bytes)
            }

            /// Return the exact network bytes.
            pub const fn bytes(self) -> [u8; 8] {
                self.0
            }

            fn from_raw(raw: $raw) -> Self {
                Self(raw.bytes)
            }

            #[allow(dead_code)]
            fn into_raw(self) -> $raw {
                $raw { bytes: self.0 }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                for byte in self.0 {
                    write!(formatter, "{byte:02x}")?;
                }
                Ok(())
            }
        }
    };
}

audio_id!(
    AudioChannelId,
    abl_link_audio_channel_id,
    "Persistent identity of one Link Audio channel."
);
audio_id!(
    AudioPeerId,
    abl_link_audio_peer_id,
    "Persistent identity of one Link Audio peer."
);
audio_id!(
    AudioSessionId,
    abl_link_audio_session_id,
    "Identity of the Link session that produced an audio buffer."
);

/// A discovered Link Audio channel and its mutable display metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioChannel {
    /// Persistent channel identity.
    pub id: AudioChannelId,
    /// Current channel display name.
    pub name: String,
    /// Persistent identity of the publishing peer.
    pub peer_id: AudioPeerId,
    /// Current publishing-peer display name.
    pub peer_name: String,
}

/// Failure at the safe Link Audio boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioError {
    /// A name contained a NUL byte that cannot cross the C boundary.
    InteriorNul,
    /// A native constructor returned no object.
    NativeConstruction(&'static str),
    /// Native string data was not valid UTF-8.
    InvalidUtf8,
    /// A buffer shape exceeded its retained native storage.
    InvalidBufferShape,
}

impl fmt::Display for AudioError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InteriorNul => formatter.write_str("Link Audio name contains an interior NUL"),
            Self::NativeConstruction(kind) => {
                write!(formatter, "Link Audio could not construct native {kind}")
            }
            Self::InvalidUtf8 => formatter.write_str("Link Audio returned an invalid UTF-8 name"),
            Self::InvalidBufferShape => {
                formatter.write_str("Link Audio buffer shape exceeds retained storage")
            }
        }
    }
}

impl Error for AudioError {}

impl AblLink {
    /// Whether audio discovery and exchange are enabled on this Link object.
    pub fn is_link_audio_enabled(&self) -> bool {
        // SAFETY: `self.link` remains valid for this shared, realtime-safe query.
        unsafe { abl_link_audio_is_link_audio_enabled(self.link) }
    }

    /// Enable or disable audio discovery and exchange on this Link object.
    pub fn enable_link_audio(&self, enabled: bool) {
        // SAFETY: `self.link` remains valid and the C API accepts any boolean.
        unsafe { abl_link_audio_enable_link_audio(self.link, enabled) }
    }

    /// Read the local peer display name.
    pub fn link_audio_peer_name(&self) -> Result<String, AudioError> {
        copy_native_string(|buffer, capacity| {
            // SAFETY: the helper supplies either a null pointer with zero capacity or
            // writable storage of exactly `capacity` bytes.
            unsafe { abl_link_audio_peer_name(self.link, buffer, capacity) }
        })
    }

    /// Set the local peer display name without changing persistent identity.
    pub fn set_link_audio_peer_name(&self, name: &str) -> Result<(), AudioError> {
        let name = CString::new(name).map_err(|_| AudioError::InteriorNul)?;
        // SAFETY: the C string is valid for the duration of the copying call.
        unsafe { abl_link_audio_set_peer_name(self.link, name.as_ptr()) };
        Ok(())
    }

    /// Copy the current channel catalog, including persistent channel and peer IDs.
    pub fn link_audio_channels(&self) -> Result<Vec<AudioChannel>, AudioError> {
        // SAFETY: the returned allocation is owned by the C API until freed below.
        let raw = unsafe { abl_link_audio_get_channels(self.link) };
        let guard = ChannelListGuard(raw);
        if guard.0.count == 0 {
            return Ok(Vec::new());
        }
        let Some(channels) = NonNull::new(guard.0.channels) else {
            return Err(AudioError::NativeConstruction("channel catalog"));
        };
        // SAFETY: a nonempty list returned by the C API contains `count` initialized
        // channel records and remains alive through `guard`.
        let channels = unsafe { std::slice::from_raw_parts(channels.as_ptr(), guard.0.count) };
        channels
            .iter()
            .map(|channel| {
                Ok(AudioChannel {
                    id: AudioChannelId::from_raw(channel.id),
                    name: copy_c_string(channel.name)?,
                    peer_id: AudioPeerId::from_raw(channel.peer_id),
                    peer_name: copy_c_string(channel.peer_name)?,
                })
            })
            .collect()
    }
}

struct ChannelListGuard(abl_link_audio_channel_list);

impl Drop for ChannelListGuard {
    fn drop(&mut self) {
        // SAFETY: this guard owns the one allocation returned by the C API.
        unsafe { abl_link_audio_free_channel_list(self.0) };
    }
}

fn copy_native_string(read: impl Fn(*mut c_char, usize) -> usize) -> Result<String, AudioError> {
    let required = read(std::ptr::null_mut(), 0);
    let mut bytes = vec![0_u8; required.saturating_add(1)];
    let actual = read(bytes.as_mut_ptr().cast(), bytes.len());
    if actual > required {
        bytes.resize(actual.saturating_add(1), 0);
        let repeated = read(bytes.as_mut_ptr().cast(), bytes.len());
        if repeated > actual {
            return Err(AudioError::NativeConstruction("stable string snapshot"));
        }
    }
    copy_c_string(bytes.as_ptr().cast())
}

fn copy_c_string(pointer: *const c_char) -> Result<String, AudioError> {
    let pointer =
        NonNull::new(pointer.cast_mut()).ok_or(AudioError::NativeConstruction("string"))?;
    // SAFETY: all strings returned by the C wrapper are NUL terminated and remain
    // alive for the duration of this copy.
    unsafe { CStr::from_ptr(pointer.as_ptr()) }
        .to_str()
        .map(str::to_owned)
        .map_err(|_| AudioError::InvalidUtf8)
}

/// An announced Link Audio channel tied to one existing [`AblLink`] object.
///
/// This type is deliberately not `Send` or `Sync`. Create, rename, retain, and
/// destroy it on the provider-owned audio worker.
pub struct AudioSink {
    raw: abl_link_audio_sink,
    _thread_bound: PhantomData<Rc<()>>,
}

// SAFETY: `AudioSink` uniquely owns its C++ handle. Ableton documents the
// retain, capacity, and identity operations used after construction as
// realtime-safe. Moving that unique owner to one audio thread creates no alias.
unsafe impl Send for AudioSink {}

impl AudioSink {
    /// Announce a channel and preallocate its maximum signed sample count.
    pub fn new(link: &AblLink, name: &str, max_samples: usize) -> Result<Self, AudioError> {
        if max_samples == 0 {
            return Err(AudioError::InvalidBufferShape);
        }
        let name = CString::new(name).map_err(|_| AudioError::InteriorNul)?;
        // SAFETY: both arguments remain valid for the copying constructor call.
        let raw = unsafe { abl_link_audio_sink_create(link.link, name.as_ptr(), max_samples) };
        if raw.impl_.is_null() {
            return Err(AudioError::NativeConstruction("sink"));
        }
        Ok(Self {
            raw,
            _thread_bound: PhantomData,
        })
    }

    /// Persistent identity assigned by the underlying Link Audio sink.
    pub fn id(&self) -> AudioChannelId {
        // SAFETY: this sink owns a live native object.
        AudioChannelId::from_raw(unsafe { abl_link_audio_sink_id(self.raw) })
    }

    /// Read the mutable channel display name.
    pub fn name(&self) -> Result<String, AudioError> {
        copy_native_string(|buffer, capacity| {
            // SAFETY: the helper supplies valid output storage.
            unsafe { abl_link_audio_sink_name(self.raw, buffer, capacity) }
        })
    }

    /// Change the display name without changing [`Self::id`].
    pub fn set_name(&mut self, name: &str) -> Result<(), AudioError> {
        let name = CString::new(name).map_err(|_| AudioError::InteriorNul)?;
        // SAFETY: this sink is live and the name is a valid C string.
        unsafe { abl_link_audio_sink_set_name(self.raw, name.as_ptr()) };
        Ok(())
    }

    /// Current retained-buffer ceiling in signed samples.
    pub fn max_samples(&self) -> usize {
        // SAFETY: this sink is live and the query is realtime-safe.
        unsafe { abl_link_audio_sink_max_num_samples(self.raw) }
    }

    /// Increase the ceiling used for future retained buffers.
    pub fn request_max_samples(&self, max_samples: usize) -> Result<(), AudioError> {
        if max_samples == 0 {
            return Err(AudioError::InvalidBufferShape);
        }
        // SAFETY: this sink is live and the request is realtime-safe.
        unsafe { abl_link_audio_sink_request_max_num_samples(self.raw, max_samples) };
        Ok(())
    }

    /// Retain one writable native buffer if a subscriber is connected.
    pub fn retain_buffer(&mut self) -> Option<AudioSinkBuffer<'_>> {
        // SAFETY: the mutable borrow prevents a second retained handle through this sink.
        let mut raw = unsafe { abl_link_audio_sink_retain_buffer(self.raw) };
        // SAFETY: `raw` is initialized by the C API.
        if !unsafe { abl_link_audio_sink_buffer_is_valid(std::ptr::from_ref(&raw)) } {
            // SAFETY: even an invalid retained handle owns its C++ wrapper allocation.
            unsafe { abl_link_audio_sink_buffer_release(std::ptr::from_mut(&mut raw)) };
            return None;
        }
        Some(AudioSinkBuffer {
            raw,
            released: false,
            _sink: PhantomData,
        })
    }
}

impl Drop for AudioSink {
    fn drop(&mut self) {
        // SAFETY: this type uniquely owns its native sink and no buffer can outlive
        // the mutable borrow used to create it.
        unsafe { abl_link_audio_sink_destroy(self.raw) };
    }
}

/// One retained writable buffer that cannot outlive or alias its sink.
pub struct AudioSinkBuffer<'sink> {
    raw: abl_link_audio_sink_buffer_handle,
    released: bool,
    _sink: PhantomData<&'sink mut AudioSink>,
}

impl AudioSinkBuffer<'_> {
    /// Maximum writable signed sample count.
    pub fn max_samples(&self) -> usize {
        self.raw.max_num_samples
    }

    /// Borrow the complete writable native sample storage.
    pub fn samples_mut(&mut self) -> &mut [i16] {
        // SAFETY: a valid retained handle exposes `max_num_samples` initialized
        // elements uniquely borrowed through this handle.
        unsafe { std::slice::from_raw_parts_mut(self.raw.samples, self.raw.max_num_samples) }
    }

    /// Commit the written prefix using the exact captured session state and beat mapping.
    pub fn commit(
        mut self,
        session_state: &SessionState,
        begin_beat: f64,
        quantum: f64,
        frames: usize,
        channels: usize,
        sample_rate: u32,
    ) -> Result<(), AudioError> {
        let Some(samples) = frames.checked_mul(channels) else {
            return Err(AudioError::InvalidBufferShape);
        };
        if !matches!(channels, 1 | 2)
            || samples > self.raw.max_num_samples
            || sample_rate == 0
            || !(begin_beat.is_finite() && quantum.is_finite() && quantum > 0.0)
        {
            return Err(AudioError::InvalidBufferShape);
        }
        // SAFETY: the handle is valid, the shape was checked against its storage, and
        // the session state remains live through this copying call.
        let committed = unsafe {
            abl_link_audio_sink_buffer_commit(
                std::ptr::from_mut(&mut self.raw),
                session_state.session_state,
                begin_beat,
                quantum,
                frames,
                channels,
                sample_rate,
            )
        };
        self.released = true;
        if committed {
            Ok(())
        } else {
            Err(AudioError::InvalidBufferShape)
        }
    }
}

impl Drop for AudioSinkBuffer<'_> {
    fn drop(&mut self) {
        if !self.released {
            // SAFETY: this handle has not been committed or released yet.
            unsafe {
                abl_link_audio_sink_buffer_release(std::ptr::from_mut(&mut self.raw));
            }
            self.released = true;
        }
    }
}

/// Owned copy of Link Audio source buffer metadata.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioSourceBufferInfo {
    /// Interleaved channel count.
    pub channels: usize,
    /// Whole frame count.
    pub frames: usize,
    /// Sender sample rate in hertz.
    pub sample_rate: u32,
    /// Sender sequence number.
    pub count: u64,
    /// Beat time in the sender's Link session.
    pub session_beat_time: f64,
    /// Sender tempo in beats per minute.
    pub tempo: f64,
    /// Sender Link session identity.
    pub session_id: AudioSessionId,
}

impl AudioSourceBufferInfo {
    fn from_raw(raw: abl_link_audio_source_buffer_info) -> Self {
        Self {
            channels: raw.num_channels,
            frames: raw.num_frames,
            sample_rate: raw.sample_rate,
            count: raw.count,
            session_beat_time: raw.session_beat_time,
            tempo: raw.tempo,
            session_id: AudioSessionId::from_raw(raw.session_id),
        }
    }

    fn into_raw(self) -> abl_link_audio_source_buffer_info {
        abl_link_audio_source_buffer_info {
            num_channels: self.channels,
            num_frames: self.frames,
            sample_rate: self.sample_rate,
            count: self.count,
            session_beat_time: self.session_beat_time,
            tempo: self.tempo,
            session_id: self.session_id.into_raw(),
        }
    }

    /// Map the first frame into one captured local Link session state.
    pub fn begin_beats(&self, state: &SessionState, quantum: f64) -> Option<f64> {
        self.map_beats(
            state,
            quantum,
            abl_link_audio_source_buffer_info_begin_beats,
        )
    }

    /// Map the boundary immediately after the final frame into one captured state.
    pub fn end_beats(&self, state: &SessionState, quantum: f64) -> Option<f64> {
        self.map_beats(state, quantum, abl_link_audio_source_buffer_info_end_beats)
    }

    fn map_beats(
        &self,
        state: &SessionState,
        quantum: f64,
        map: unsafe extern "C" fn(
            *const abl_link_audio_source_buffer_info,
            abl_link_session_state,
            f64,
            *mut f64,
        ) -> bool,
    ) -> Option<f64> {
        if !(quantum.is_finite() && quantum > 0.0) {
            return None;
        }
        let raw = self.into_raw();
        let mut beats = 0.0;
        // SAFETY: all pointers refer to live stack values for this pure mapping call.
        unsafe {
            map(
                std::ptr::from_ref(&raw),
                state.session_state,
                quantum,
                std::ptr::from_mut(&mut beats),
            )
        }
        .then_some(beats)
    }
}

/// Borrowed signed interleaved samples valid only during one native callback.
pub struct AudioSourceBuffer<'callback> {
    /// Copied metadata that remains valid after the callback if retained by value.
    pub info: AudioSourceBufferInfo,
    samples: &'callback [i16],
}

impl AudioSourceBuffer<'_> {
    /// Borrow the signed interleaved samples for this callback.
    pub fn samples(&self) -> &[i16] {
        self.samples
    }
}

type SourceCallback = dyn for<'a> Fn(&AudioSourceBuffer<'a>) + Send + Sync + 'static;

struct SourceCallbackState {
    callback: Box<SourceCallback>,
}

/// Subscription to one persistent Link Audio channel ID.
///
/// The callback pointer and sample slice never escape the native callback. Panics
/// are caught before the FFI boundary. The source remains thread-bound so its
/// destruction and callback-context lifetime have one explicit owner.
pub struct AudioSource {
    raw: abl_link_audio_source,
    callback: NonNull<SourceCallbackState>,
    _thread_bound: PhantomData<Rc<()>>,
}

impl AudioSource {
    /// Subscribe by persistent ID and copy each callback through `callback`.
    pub fn new<C>(link: &AblLink, id: AudioChannelId, callback: C) -> Result<Self, AudioError>
    where
        C: for<'a> Fn(&AudioSourceBuffer<'a>) + Send + Sync + 'static,
    {
        let callback = Box::new(SourceCallbackState {
            callback: Box::new(callback),
        });
        let callback = NonNull::new(Box::into_raw(callback)).expect("Box pointers are non-null");
        // SAFETY: the context allocation remains stable until after source destruction.
        let raw = unsafe {
            abl_link_audio_source_create(
                link.link,
                id.into_raw(),
                Some(source_callback_trampoline),
                callback.as_ptr().cast(),
            )
        };
        if raw.impl_.is_null() {
            // SAFETY: native construction failed, so no callback retained this context.
            drop(unsafe { Box::from_raw(callback.as_ptr()) });
            return Err(AudioError::NativeConstruction("source"));
        }
        Ok(Self {
            raw,
            callback,
            _thread_bound: PhantomData,
        })
    }

    /// Persistent channel ID selected by this source.
    pub fn id(&self) -> AudioChannelId {
        // SAFETY: this source owns a live native object.
        AudioChannelId::from_raw(unsafe { abl_link_audio_source_id(self.raw) })
    }
}

unsafe extern "C" fn source_callback_trampoline(
    raw: *const abl_link_audio_source_buffer,
    context: *mut c_void,
) {
    // SAFETY: the native callback contract provides either a null pointer or a live
    // buffer for the duration of this call.
    let (Some(raw), Some(context)) = (unsafe { raw.as_ref() }, NonNull::new(context)) else {
        return;
    };
    let Some(samples) = raw
        .info
        .num_frames
        .checked_mul(raw.info.num_channels)
        .filter(|_| !raw.samples.is_null())
    else {
        return;
    };
    // SAFETY: Link owns this initialized sample span until this callback returns.
    let samples = unsafe { std::slice::from_raw_parts(raw.samples, samples) };
    let buffer = AudioSourceBuffer {
        info: AudioSourceBufferInfo::from_raw(raw.info),
        samples,
    };
    // SAFETY: `AudioSource` keeps the callback allocation alive through native
    // source destruction, which unregisters callbacks before freeing this context.
    let callback = unsafe { &*context.cast::<SourceCallbackState>().as_ptr() };
    let _ = catch_unwind(AssertUnwindSafe(|| (callback.callback)(&buffer)));
}

impl Drop for AudioSource {
    fn drop(&mut self) {
        // SAFETY: native destruction unregisters the callback before the context is freed.
        unsafe { abl_link_audio_source_destroy(self.raw) };
        // SAFETY: this type uniquely owns the allocation created in `new`.
        drop(unsafe { Box::from_raw(self.callback.as_ptr()) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identities_preserve_exact_bytes() {
        let id = AudioChannelId::from_bytes(*b"channel1");
        assert_eq!(id.bytes(), *b"channel1");
        assert_eq!(id.to_string(), "6368616e6e656c31");
    }

    #[test]
    fn one_link_object_owns_tempo_and_audio_capabilities() {
        use std::time::{Duration, Instant};

        let link = AblLink::new(120.0);
        assert!(!link.is_link_audio_enabled());
        link.set_link_audio_peer_name("Neume test").unwrap();
        link.enable_link_audio(true);
        assert!(link.is_link_audio_enabled());
        let deadline = Instant::now() + Duration::from_secs(2);
        while link.link_audio_peer_name().unwrap() != "Neume test" {
            assert!(Instant::now() < deadline, "peer rename was not applied");
            std::thread::sleep(Duration::from_millis(4));
        }
        link.enable_link_audio(false);
    }

    #[test]
    fn sink_identity_survives_rename_without_catalog_guessing() {
        let link = AblLink::new(120.0);
        let mut sink = AudioSink::new(&link, "before", 128).unwrap();
        let id = sink.id();
        assert_ne!(id, AudioChannelId::default());
        sink.set_name("after").unwrap();
        assert_eq!(sink.name().unwrap(), "after");
        assert_eq!(sink.id(), id);
        assert_eq!(sink.max_samples(), 128);
    }

    #[test]
    fn invalid_names_and_shapes_fail_before_ffi() {
        let link = AblLink::new(120.0);
        assert!(matches!(
            link.set_link_audio_peer_name("bad\0name"),
            Err(AudioError::InteriorNul)
        ));
        assert!(matches!(
            AudioSink::new(&link, "channel", 0),
            Err(AudioError::InvalidBufferShape)
        ));
    }
}
