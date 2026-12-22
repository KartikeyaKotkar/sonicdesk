// SDL owns the mixer thread. Only the daemon thread touches these handles.
// SDL copies queued PCM before returning and follows the default output.
use std::ffi::{CStr, c_char, c_void};
use std::ptr::null;
use std::time::{Duration, Instant};

#[repr(C)]
struct Spec {
    format: u32,
    channels: i32,
    freq: i32,
}
type Stream = *mut c_void;
#[cfg_attr(target_os = "macos", link(name = "SDL3", kind = "framework"))]
#[cfg_attr(not(target_os = "macos"), link(name = "SDL3"))]
unsafe extern "C" {
    fn SDL_SetHint(name: *const c_char, value: *const c_char) -> bool;
    fn SDL_Init(flags: u32) -> bool;
    fn SDL_Quit();
    fn SDL_GetError() -> *const c_char;
    fn SDL_OpenAudioDevice(id: u32, spec: *const Spec) -> u32;
    fn SDL_CloseAudioDevice(id: u32);
    fn SDL_CreateAudioStream(src: *const Spec, dst: *const Spec) -> Stream;
    fn SDL_DestroyAudioStream(s: Stream);
    fn SDL_BindAudioStream(id: u32, s: Stream) -> bool;
    fn SDL_GetAudioStreamQueued(s: Stream) -> i32;
    fn SDL_SetAudioStreamFrequencyRatio(s: Stream, r: f32) -> bool;
    fn SDL_PutAudioStreamData(s: Stream, data: *const c_void, len: i32) -> bool;
    fn SDL_FlushAudioStream(s: Stream) -> bool;
    fn SDL_ClearAudioStream(s: Stream) -> bool;
}
fn error() -> String {
    unsafe {
        CStr::from_ptr(SDL_GetError())
            .to_string_lossy()
            .into_owned()
    }
}
pub struct Mixer {
    device: u32,
    voices: Vec<Stream>,
    last_play: Instant,
}
impl Mixer {
    pub fn open() -> Result<Self, String> {
        unsafe {
            SDL_SetHint(c"SDL_AUDIO_DEVICE_SAMPLE_FRAMES".as_ptr(), c"256".as_ptr());
            if !SDL_Init(0x10) {
                let message = error();
                SDL_Quit();
                return Err(message);
            }
            let mixer = Self {
                device: SDL_OpenAudioDevice(u32::MAX, null()),
                voices: vec![],
                last_play: Instant::now(),
            };
            if mixer.device == 0 {
                return Err(error());
            }
            Ok(mixer)
        }
    }
    // Close the physical stream promptly but keep the backend warm for short gaps.
    pub fn release_idle(&mut self, now: Instant) -> Option<Instant> {
        let sleep = self.last_play + Duration::from_secs(1);
        let unload = self.last_play + Duration::from_secs(30);
        if now < sleep {
            return Some(sleep);
        }
        self.close_device();
        (now < unload).then_some(unload)
    }
    fn close_device(&mut self) {
        unsafe {
            for stream in self.voices.drain(..) {
                SDL_DestroyAudioStream(stream);
            }
            if self.device != 0 {
                SDL_CloseAudioDevice(self.device);
                self.device = 0;
            }
        }
    }
    pub fn silence(&mut self) -> Result<(), String> {
        for &s in &self.voices {
            if !unsafe { SDL_ClearAudioStream(s) } {
                return Err(error());
            }
        }
        Ok(())
    }
    pub fn play(
        &mut self,
        pcm: &[u8],
        gain: f32,
        pitch: f32,
        pan: f32,
        limit: usize,
    ) -> Result<bool, String> {
        unsafe {
            if self.device == 0 {
                self.device = SDL_OpenAudioDevice(u32::MAX, null());
                if self.device == 0 {
                    return Err(error());
                }
            }
            let mut free = None;
            for &s in self.voices.iter().take(limit) {
                match SDL_GetAudioStreamQueued(s) {
                    -1 => return Err(error()),
                    0 => {
                        free = Some(s);
                        break;
                    }
                    _ => {}
                }
            }
            let s = if let Some(s) = free {
                s
            } else {
                if self.voices.len() >= limit {
                    return Ok(false);
                }
                let spec = Spec {
                    format: 0x8010,
                    channels: 2,
                    freq: 48000,
                };
                let s = SDL_CreateAudioStream(&spec, null());
                if s.is_null() {
                    return Err(error());
                }
                self.voices.push(s);
                if !SDL_BindAudioStream(self.device, s) {
                    return Err(error());
                }
                s
            };
            let stereo = stereo(pcm, gain, pan);
            if !SDL_SetAudioStreamFrequencyRatio(s, pitch)
                || !SDL_PutAudioStreamData(s, stereo.as_ptr().cast(), stereo.len() as i32)
                || !SDL_FlushAudioStream(s)
            {
                return Err(error());
            }
            self.last_play = Instant::now();
            Ok(true)
        }
    }
}
fn stereo(pcm: &[u8], gain: f32, pan: f32) -> Vec<u8> {
    let mut out = Vec::with_capacity(pcm.len() * 2);
    let gains = [gain * (1. - pan.max(0.)), gain * (1. + pan.min(0.))];
    for pair in pcm.as_chunks::<2>().0 {
        let sample = i16::from_le_bytes([pair[0], pair[1]]) as f32;
        for g in gains {
            out.extend_from_slice(&((sample * g) as i16).to_le_bytes())
        }
    }
    out
}
impl Drop for Mixer {
    fn drop(&mut self) {
        self.close_device();
        unsafe { SDL_Quit() }
    }
}
#[test]
fn stereo_balance() {
    assert_eq!(stereo(&[100, 0], 0.5, -1.), [50, 0, 0, 0]);
    assert_eq!(stereo(&[100, 0], 1., 1.), [0, 0, 100, 0]);
}
