//! The two sources that go into the mix.

use std::num::NonZero;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;
use std::time::Duration;

use rodio::Source;

/// Silence without end. It keeps the mix from finishing, and its `Arc` lives as long as the mix is
/// being played: when the device is closed or could not be opened, it is gone.
pub(crate) struct Silence(#[allow(dead_code)] pub Arc<()>);

impl Iterator for Silence {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        Some(0.0)
    }
}

impl Source for Silence {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> NonZero<u16> {
        crate::CHANNELS
    }
    fn sample_rate(&self) -> NonZero<u32> {
        crate::RATE
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// A sound being decoded. A damaged file that makes the decoder panic ends the sound: on Windows
/// and macOS that panic would happen inside the system's audio callback and close the game.
pub(crate) struct Guarded<S> {
    source: Option<S>,
    /// Counts the sounds that are still in the mix.
    _queued: Arc<()>,
}

impl<S: Source> Guarded<S> {
    /// `None` when `open` fails or panics.
    pub(crate) fn new(queued: Arc<()>, open: impl FnOnce() -> Option<S>) -> Option<Self> {
        let source = catch_unwind(AssertUnwindSafe(open)).ok()??;
        Some(Self {
            source: Some(source),
            _queued: queued,
        })
    }
}

impl<S: Source> Iterator for Guarded<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let source = self.source.as_mut()?;
        let sample = catch_unwind(AssertUnwindSafe(|| source.next()));
        let sample = sample.ok().flatten().filter(|s| s.is_finite());
        if sample.is_none() {
            self.source = None;
        }
        sample
    }
}

impl<S: Source> Source for Guarded<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.source
            .as_ref()
            .map_or(Some(0), Source::current_span_len)
    }
    fn channels(&self) -> NonZero<u16> {
        self.source
            .as_ref()
            .map_or(crate::CHANNELS, Source::channels)
    }
    fn sample_rate(&self) -> NonZero<u32> {
        self.source
            .as_ref()
            .map_or(crate::RATE, Source::sample_rate)
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}
