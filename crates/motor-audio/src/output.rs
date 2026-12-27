//! The default sound device of each system.

#[cfg(target_os = "linux")]
use std::{os::unix::net::UnixStream, path::PathBuf};

use rodio::mixer::MixerSource;

/// The key PulseAudio programs share. PulseAudio makes the file itself. With PipeWire there may be no
/// file: it takes any key, but only of this length.
#[cfg(target_os = "linux")]
fn cookie(path: Option<PathBuf>) -> Vec<u8> {
    const LENGTH: usize = 256;
    path.and_then(|p| std::fs::read(p).ok())
        .filter(|key| key.len() == LENGTH)
        .unwrap_or_else(|| vec![0; LENGTH])
}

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
    let socket = UnixStream::connect(pulseaudio::socket_path_from_env()?).ok()?;
    let cookie = cookie(pulseaudio::cookie_path_from_env());
    let client = pulseaudio::Client::new_unix(c"Orbit Engine", socket, Some(cookie)).ok()?;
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

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn a_missing_or_broken_cookie_still_has_the_length_the_server_wants() {
        let file = std::env::temp_dir().join(format!("orbit-cookie-{}", std::process::id()));
        assert_eq!(cookie(None), [0; 256]);
        assert_eq!(cookie(Some(file.clone())), [0; 256]);
        std::fs::write(&file, []).unwrap();
        assert_eq!(cookie(Some(file.clone())), [0; 256]);
        std::fs::write(&file, [7; 256]).unwrap();
        assert_eq!(cookie(Some(file.clone())), [7; 256]);
        std::fs::remove_file(file).unwrap();
    }
}
