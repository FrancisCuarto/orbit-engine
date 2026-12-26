//! The default sound device of each system.

use rodio::mixer::MixerSource;

/// Opens the default sound device playing `source`. What it returns keeps it open.
///
/// It talks to PulseAudio or PipeWire through their socket, so nothing has to be installed or
/// linked.
#[cfg(target_os = "linux")]
pub(crate) fn open(mut source: MixerSource) -> Option<impl Sized> {
    use pulseaudio::protocol::{
        stream::{BufferAttr, StreamFlags},
        ChannelMap, ChannelVolume, PlaybackStreamParams, SampleFormat, SampleSpec, DEFAULT_SINK,
    };
    use pulseaudio::AsPlaybackSource;

    let params = PlaybackStreamParams {
        sample_spec: SampleSpec {
            format: SampleFormat::Float32Le,
            channels: 2,
            sample_rate: crate::RATE.get(),
        },
        channel_map: ChannelMap::stereo(),
        cvolume: Some(ChannelVolume::norm(2)),
        sink_name: Some(DEFAULT_SINK.to_owned()),
        buffer_attr: BufferAttr {
            // 50 ms of two 4-byte channels.
            target_length: crate::RATE.get() / 20 * 8,
            ..Default::default()
        },
        flags: StreamFlags {
            adjust_latency: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let fill = move |buf: &mut [u8]| {
        for sample in buf.as_chunks_mut::<4>().0 {
            *sample = source.next().unwrap_or(0.0).to_le_bytes();
        }
        buf.len()
    };
    let client = pulseaudio::Client::from_env(c"Orbit Engine").ok()?;
    let stream =
        pollster::block_on(client.create_playback_stream(params, fill.as_playback_source()))
            .ok()?;
    Some((client, stream))
}

/// Opens the default sound device playing `source`. What it returns keeps it open.
#[cfg(not(target_os = "linux"))]
pub(crate) fn open(source: MixerSource) -> Option<impl Sized> {
    let mut sink = rodio::DeviceSinkBuilder::open_default_sink().ok()?;
    sink.log_on_drop(false);
    sink.mixer().add(source);
    Some(sink)
}
