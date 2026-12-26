//! Plays a game's music and sounds, for Studio's Play and for exported games. The simulation
//! only says what should be heard (`SimEvent::Sound` and the scene's music).

mod output;
mod source;

use std::fs::File;
use std::io::{BufReader, Seek};
use std::num::NonZero;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Weak};

use motor_core::assets::sound_seconds;
use motor_core::{SimEvent, World};
use rodio::mixer::{mixer, Mixer, MixerSource};
use rodio::{Decoder, Player};

use source::{Guarded, Silence};

pub(crate) const CHANNELS: NonZero<u16> = NonZero::new(2).unwrap();
pub(crate) const RATE: NonZero<u32> = NonZero::new(48000).unwrap();
/// Most sounds playing at once, without the music. One more takes the place of the oldest.
const MAX_EFFECTS: usize = 32;
/// Most sounds waiting in the mix. A device that stops asking for samples (macOS without any output
/// does) would gather one open file for each sound of the game.
const MAX_QUEUED: usize = 64;

/// Plays a game's music and sounds. Without a sound device or a file there is silence, never an
/// error.
#[derive(Default)]
pub struct Audio {
    /// The mix, from the first sound on: a game without sounds never touches the sound card.
    mix: Option<Mix>,
    dir: Option<PathBuf>,
    /// The scene's music. Without a player when its file cannot be played: it is not tried again.
    music: Option<(String, Option<Player>)>,
    effects: Vec<Player>,
    paused: bool,
    listening: Option<(String, Player)>,
}

struct Mix {
    mixer: Mixer,
    playing: Weak<()>,
    /// Each sound in the mix has a copy.
    queued: Arc<()>,
    /// Dropping it closes the sound device.
    _open: Option<mpsc::Sender<()>>,
}

fn new_mix() -> (Mix, MixerSource) {
    let (mixer, source) = mixer(CHANNELS, RATE);
    let alive = Arc::new(());
    let playing = Arc::downgrade(&alive);
    mixer.add(Silence(alive));
    let mix = Mix {
        mixer,
        playing,
        queued: Arc::new(()),
        _open: None,
    };
    (mix, source)
}

impl Mix {
    /// Opens the sound device in another thread, because it can take a while.
    fn open() -> Self {
        let (mut mix, source) = new_mix();
        let (open, closed) = mpsc::channel::<()>();
        mix._open = Some(open);
        // Without a thread there is silence, like without a device.
        let _ = std::thread::Builder::new()
            .name("audio".into())
            .spawn(move || {
                let device = output::open(source);
                if device.is_some() {
                    let _ = closed.recv();
                }
            });
        mix
    }

    /// False once it is known that nobody will hear it.
    fn is_heard(&self) -> bool {
        self.playing.strong_count() > 0
    }
}

impl Audio {
    /// For tests: no sound device; what would be heard comes out of the iterator (48000 Hz, stereo).
    pub fn offline() -> (Self, impl Iterator<Item = f32>) {
        let (mix, source) = new_mix();
        let audio = Self {
            mix: Some(mix),
            ..Self::default()
        };
        (audio, source)
    }

    /// The `assets/` folder. Another folder stops everything.
    pub fn set_dir(&mut self, dir: Option<PathBuf>) {
        if self.dir != dir {
            self.stop();
            self.listening = None;
            self.dir = dir;
        }
    }

    /// Once per frame of Play: the scene's music and the frame's `Sound` events.
    pub fn frame(&mut self, world: &World, events: &[SimEvent]) {
        let music = world.config.music.as_ref();
        match (&self.music, music) {
            (Some((file, player)), Some(m)) if *file == m.file => {
                if let Some(player) = player {
                    player.set_volume(m.vol);
                }
            }
            _ => {
                // The old one stops before the new one starts.
                self.music = None;
                self.music = music.map(|m| (m.file.clone(), self.start(&m.file, m.vol, true)));
            }
        }
        // The same file twice in a frame is one sound, as loud as the loudest.
        let mut sounds: Vec<(&str, f32)> = Vec::new();
        for event in events {
            if let SimEvent::Sound { file, vol } = event {
                match sounds.iter_mut().find(|(f, _)| f == file) {
                    Some((_, v)) => *v = v.max(*vol),
                    None => sounds.push((file, *vol)),
                }
            }
        }
        for (file, vol) in sounds {
            let Some(player) = self.start(file, vol, false) else {
                continue;
            };
            self.effects.retain(|p| !p.empty());
            if self.effects.len() == MAX_EFFECTS {
                self.effects.remove(0);
            }
            self.effects.push(player);
        }
        self.hold();
    }

    /// Holds the music and the sounds where they are, or goes on.
    pub fn set_paused(&mut self, paused: bool) {
        if self.paused != paused {
            self.paused = paused;
            self.hold();
        }
    }

    /// Stops the music and the sounds of the game.
    pub fn stop(&mut self) {
        self.music = None;
        self.effects.clear();
        self.forget_lost_device();
    }

    /// If the device was lost or was not there, the next sound looks for one again.
    fn forget_lost_device(&mut self) {
        if self.mix.as_ref().is_some_and(|m| !m.is_heard()) {
            self.mix = None;
        }
    }

    /// Plays one file to hear it, or stops it if it is the one playing.
    pub fn listen(&mut self, file: &str, vol: f32) {
        let same = self.listening() == Some(file);
        self.listening = None;
        if !same {
            self.forget_lost_device();
            self.listening = self
                .start(file, vol, false)
                .map(|player| (file.to_string(), player));
        }
    }

    /// The file being heard with [`Self::listen`].
    pub fn listening(&self) -> Option<&str> {
        let (file, player) = self.listening.as_ref()?;
        let heard = self.mix.as_ref().is_some_and(Mix::is_heard);
        (heard && !player.empty()).then_some(file)
    }

    fn hold(&self) {
        let music = self.music.iter().filter_map(|(_, p)| p.as_ref());
        for player in music.chain(&self.effects) {
            if self.paused {
                player.pause();
            } else {
                player.play();
            }
        }
    }

    // shortcut: reads the file each time it plays, cache it if a game shows hitches
    fn start(&mut self, file: &str, vol: f32, repeat: bool) -> Option<Player> {
        let mut data = BufReader::new(File::open(self.dir.as_ref()?.join(file)).ok()?);
        // The decoder does not check everything: it divides by a sample rate of 0.
        sound_seconds(&mut data)?;
        data.rewind().ok()?;
        let mix = self.mix.get_or_insert_with(Mix::open);
        let queued = mix.queued.clone();
        if !mix.is_heard() || Arc::strong_count(&queued) > MAX_QUEUED {
            return None;
        }
        let player = Player::connect_new(&mix.mixer);
        player.set_volume(vol);
        if repeat {
            player.append(Guarded::new(queued, || Decoder::new_looped(data).ok())?);
        } else {
            player.append(Guarded::new(queued, || Decoder::new(data).ok())?);
        }
        Some(player)
    }
}
