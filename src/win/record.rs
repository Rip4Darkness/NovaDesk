//! Records a display, a window or a part of a display, with Windows' own capture and its own video encoder.
use super::wide;
use crate::track::{LATE, RATE, Track};
use std::{path::{Path, PathBuf}, sync::mpsc::{Receiver, Sender, channel}, time::{Duration, Instant}};
use windows::{
    Foundation::TypedEventHandler,
    Graphics::{Capture::*, DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat}, SizeInt32},
    Win32::{
        Foundation::{HMODULE, HWND},
        Graphics::{Direct3D::*, Direct3D11::*, Dxgi::{Common::DXGI_SAMPLE_DESC, IDXGIDevice}, Gdi::HMONITOR},
        Media::{Audio::*, MediaFoundation::*},
        System::{Com::*, WinRT::{Direct3D11::*, Graphics::Capture::IGraphicsCaptureItemInterop, RO_INIT_MULTITHREADED, RoInitialize}},
    },
    core::*,
};

const FPS: u32 = 60;
/// Windows counts time in tenths of a microsecond.
const SECOND: u64 = 10_000_000;

#[derive(Clone, Copy)]
pub enum What {
    /// A display, and the part of it to record: left, top, width and height in its own pixels.
    Display(isize, Option<[i32; 4]>),
    Window(isize),
}

pub enum Went {
    /// How big the picture is.
    Started(u32, u32),
    /// The file, or nothing when it was thrown away.
    Done(Option<PathBuf>),
    Failed(String),
}

enum Order {
    Pause(bool),
    Mic(bool),
    End(bool),
}

pub struct Recorder(Sender<Order>, std::thread::JoinHandle<()>);

impl Recorder {
    pub fn start(what: What, sound: bool, mic: bool, file: PathBuf, went: impl Fn(Went) + Send + 'static) -> Recorder {
        let (send, orders) = channel();
        let work = std::thread::spawn(move || {
            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
                let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL);
            }
            let done = record(what, sound, mic, &file, &orders, &went);
            went(match done {
                Ok(true) => Went::Done(Some(file)),
                Ok(false) => { let _ = std::fs::remove_file(&file); Went::Done(None) }
                Err(e) => { let _ = std::fs::remove_file(&file); Went::Failed(format!("{} ({:#010x})", e.message(), e.code().0)) }
            });
            unsafe {
                let _ = MFShutdown();
            }
        });
        Recorder(send, work)
    }

    pub fn pause(&self, on: bool) {
        let _ = self.0.send(Order::Pause(on));
    }

    pub fn mic(&self, on: bool) {
        let _ = self.0.send(Order::Mic(on));
    }

    /// Finishes the file, or throws it away.
    pub fn end(&self, keep: bool) {
        let _ = self.0.send(Order::End(keep));
    }

    /// Saves it, and waits until that is done.
    pub fn finish(self) {
        self.end(true);
        let _ = self.1.join();
    }
}

/// Windows' capture, always holding the newest picture.
struct Camera {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    outer: IDirect3DDevice,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    size: SizeInt32,
    /// The part that is recorded: left, top, width and height.
    part: [u32; 4],
    newest: ID3D11Texture2D,
    seen: bool,
    gone: Receiver<()>,
}

impl Camera {
    fn open(what: What) -> Result<Camera> {
        unsafe {
            let (mut device, mut context) = (None, None);
            let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), flags, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context))?;
            let (device, context) = (device.ok_or(Error::empty())?, context.ok_or(Error::empty())?);
            // The encoder uses it from its own threads.
            let _ = device.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
            let outer: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>()?)?.cast()?;
            let maker: IGraphicsCaptureItemInterop = factory::<GraphicsCaptureItem, _>()?;
            let item: GraphicsCaptureItem = match what {
                What::Display(display, _) => maker.CreateForMonitor(HMONITOR(display as _))?,
                What::Window(window) => maker.CreateForWindow(HWND(window as _))?,
            };
            let size = item.Size()?;
            let [x, y, w, h] = match what {
                What::Display(_, Some([x, y, w, h])) => {
                    let (x, y) = (x.clamp(0, size.Width - 2), y.clamp(0, size.Height - 2));
                    [x, y, w.clamp(2, size.Width - x), h.clamp(2, size.Height - y)]
                }
                _ => [0, 0, size.Width, size.Height],
            };
            // Video is stored in blocks of two by two.
            let part = [x as u32, y as u32, (w as u32 & !1).max(2), (h as u32 & !1).max(2)];
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&outer, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size)?;
            let session = pool.CreateCaptureSession(&item)?;
            // The yellow frame Windows draws around what is captured. Older versions always draw it.
            let _ = GraphicsCaptureAccess::RequestAccessAsync(GraphicsCaptureAccessKind::Borderless).and_then(|a| a.join());
            let _ = session.SetIsBorderRequired(false);
            let (tell, gone) = channel();
            item.Closed(&TypedEventHandler::new(move |_, _| { let _ = tell.send(()); Ok(()) }))?;
            let newest = texture(&device, part[2], part[3])?;
            session.StartCapture()?;
            Ok(Camera { device, context, outer, pool, session, size, part, newest, seen: false, gone })
        }
    }

    /// Takes the newest picture, if there is a new one.
    fn look(&mut self) -> Result<()> {
        let mut frame = None;
        while let Ok(next) = self.pool.TryGetNextFrame() {
            frame = Some(next);
        }
        let Some(frame) = frame else { return Ok(()) };
        let size = frame.ContentSize()?;
        unsafe {
            let from: ID3D11Texture2D = frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
            let [x, y, w, h] = self.part;
            let edge = |at: u32, long: u32, room: i32| (at + long).min(room.max(0) as u32);
            let area = D3D11_BOX { left: x, top: y, front: 0, right: edge(x, w, size.Width.min(self.size.Width)), bottom: edge(y, h, size.Height.min(self.size.Height)), back: 1 };
            if area.right > area.left && area.bottom > area.top {
                self.context.CopySubresourceRegion(&self.newest, 0, 0, 0, 0, &from, 0, Some(&area));
                self.seen = true;
            }
        }
        // A window that was resized keeps the size the video began with, but Windows needs room for all of it.
        if size != self.size && size.Width > 0 && size.Height > 0 {
            self.size = size;
            self.newest = texture(&self.device, self.part[2], self.part[3])?;
            self.pool.Recreate(&self.outer, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size)?;
        }
        Ok(())
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

fn texture(device: &ID3D11Device, w: u32, h: u32) -> Result<ID3D11Texture2D> {
    let like = D3D11_TEXTURE2D_DESC {
        Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32, ..Default::default()
    };
    let mut out = None;
    unsafe { device.CreateTexture2D(&like, None, Some(&mut out))? };
    out.ok_or(Error::empty())
}

/// One thing that makes sound: what the speakers play, or the microphone.
struct Ear {
    client: IAudioClient,
    packets: IAudioCaptureClient,
    track: Track,
}

impl Ear {
    fn open(mic: bool) -> Result<Ear> {
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = all.GetDefaultAudioEndpoint(if mic { eCapture } else { eRender }, if mic { eCommunications } else { eConsole })?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            // 3: numbers with a decimal point.
            let form = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: RATE as u32, nAvgBytesPerSec: RATE as u32 * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
            let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY | if mic { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK };
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, SECOND as i64 / 2, 0, &form, None)?;
            let packets = client.GetService()?;
            client.Start()?;
            Ok(Ear { client, packets, track: Track::default() })
        }
    }

    /// Takes in what was heard until now. `quiet`: it is thrown away.
    fn listen(&mut self, now: u64, quiet: bool) -> Result<()> {
        unsafe {
            while self.packets.GetNextPacketSize()? > 0 {
                let (mut data, mut count, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.packets.GetBuffer(&mut data, &mut count, &mut flags, None, None)?;
                if !quiet && count > 0 {
                    if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                        self.track.add(vec![[0.0; 2]; count as usize].into_iter(), now);
                    } else {
                        self.track.add(std::slice::from_raw_parts(data as *const [f32; 2], count as usize).iter().copied(), now);
                    }
                }
                self.packets.ReleaseBuffer(count)?;
            }
        }
        Ok(())
    }
}

impl Drop for Ear {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

/// The video file, and the encoder in front of it.
struct Film {
    writer: IMFSinkWriter,
    blanks: IMFVideoSampleAllocatorEx,
    video: u32,
    audio: u32,
}

fn pair(high: u32, low: u32) -> u64 {
    (high as u64) << 32 | low as u64
}

impl Film {
    /// The graphics card's encoder if it has one that works, and otherwise Windows' own.
    fn open(device: &ID3D11Device, file: &Path, w: u32, h: u32) -> Result<Film> {
        Self::with(device, file, w, h, true).or_else(|_| Self::with(device, file, w, h, false))
    }

    fn with(device: &ID3D11Device, file: &Path, w: u32, h: u32, card: bool) -> Result<Film> {
        unsafe {
            let (mut token, mut manager) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager: IMFDXGIDeviceManager = manager.ok_or(Error::empty())?;
            manager.ResetDevice(device, token)?;
            let mut how = None;
            MFCreateAttributes(&mut how, 4)?;
            let how: IMFAttributes = how.ok_or(Error::empty())?;
            how.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, &manager)?;
            how.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, card as u32)?;
            // The clock below sets the pace already.
            how.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
            how.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
            let writer = MFCreateSinkWriterFromURL(&wide(file), None, &how)?;

            let picture = |kind: &GUID| -> Result<IMFMediaType> {
                let t = MFCreateMediaType()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                t.SetGUID(&MF_MT_SUBTYPE, kind)?;
                t.SetUINT64(&MF_MT_FRAME_SIZE, pair(w, h))?;
                t.SetUINT64(&MF_MT_FRAME_RATE, pair(FPS, 1))?;
                t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
                t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                Ok(t)
            };
            // H.264 plays everywhere, but ends at 4096 across.
            let big = w.max(h) > 4096;
            let out = picture(if big { &MFVideoFormat_HEVC } else { &MFVideoFormat_H264 })?;
            let rate = (w as u64 * h as u64 * FPS as u64 / 10).clamp(3_000_000, 45_000_000) as u32;
            out.SetUINT32(&MF_MT_AVG_BITRATE, rate)?;
            out.SetUINT32(&MF_MT_MAX_KEYFRAME_SPACING, FPS * 2)?;
            if !big {
                out.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
            }
            out.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
            out.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
            let video = writer.AddStream(&out)?;
            let given = picture(&MFVideoFormat_ARGB32)?;
            // Given with the picture's format, because AMD's encoder accepts the bit rate later on but doesn't keep to it.
            // The whole pictures every two seconds are what makes jumping around in the video quick.
            let mut wishes = None;
            MFCreateAttributes(&mut wishes, 4)?;
            let wishes: IMFAttributes = wishes.ok_or(Error::empty())?;
            for (what, value) in [
                (CODECAPI_AVEncCommonRateControlMode, eAVEncCommonRateControlMode_PeakConstrainedVBR.0 as u32), (CODECAPI_AVEncCommonMeanBitRate, rate),
                (CODECAPI_AVEncCommonMaxBitRate, rate * 3 / 2), (CODECAPI_AVEncMPVGOPSize, FPS * 2),
            ] {
                wishes.SetUINT32(&what, value)?;
            }
            // An encoder that doesn't know them works without them too.
            writer.SetInputMediaType(video, &given, &wishes).or_else(|_| writer.SetInputMediaType(video, &given, None))?;

            let sound = |kind: &GUID| -> Result<IMFMediaType> {
                let t = MFCreateMediaType()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                t.SetGUID(&MF_MT_SUBTYPE, kind)?;
                t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE as u32)?;
                t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
                Ok(t)
            };
            let out = sound(&MFAudioFormat_AAC)?;
            out.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24_000)?;
            let audio = writer.AddStream(&out)?;
            let plain = sound(&MFAudioFormat_PCM)?;
            plain.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
            plain.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE as u32 * 4)?;
            writer.SetInputMediaType(audio, &plain, None)?;
            writer.BeginWriting()?;

            let mut blanks = std::ptr::null_mut();
            MFCreateVideoSampleAllocatorEx(&IMFVideoSampleAllocatorEx::IID, &mut blanks)?;
            let blanks = IMFVideoSampleAllocatorEx::from_raw(blanks);
            blanks.SetDirectXManager(&manager)?;
            let mut how = None;
            MFCreateAttributes(&mut how, 2)?;
            let how: IMFAttributes = how.ok_or(Error::empty())?;
            how.SetUINT32(&MF_SA_D3D11_BINDFLAGS, (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32)?;
            how.SetUINT32(&MF_SA_D3D11_USAGE, D3D11_USAGE_DEFAULT.0 as u32)?;
            blanks.InitializeSampleAllocatorEx(4, 24, &how, &given)?;
            Ok(Film { writer, blanks, video, audio })
        }
    }

    /// False when the encoder is behind and has no room for another picture.
    fn show(&self, camera: &Camera, number: u64) -> Result<bool> {
        unsafe {
            let sample = match self.blanks.AllocateSample() {
                Ok(s) => s,
                Err(e) if e.code() == MF_E_SAMPLEALLOCATOR_EMPTY => return Ok(false),
                Err(e) => return Err(e),
            };
            let buffer = sample.GetBufferByIndex(0)?;
            let inner: IMFDXGIBuffer = buffer.cast()?;
            let mut to = std::ptr::null_mut();
            inner.GetResource(&ID3D11Texture2D::IID, &mut to)?;
            let to = ID3D11Texture2D::from_raw(to);
            camera.context.CopySubresourceRegion(&to, inner.GetSubresourceIndex()?, 0, 0, 0, &camera.newest, 0, None);
            // Otherwise the encoder takes the picture for an empty one.
            buffer.SetCurrentLength(buffer.GetMaxLength()?)?;
            sample.SetSampleTime((number * SECOND / FPS as u64) as i64)?;
            sample.SetSampleDuration((SECOND / FPS as u64) as i64)?;
            self.writer.WriteSample(self.video, &sample)?;
            Ok(true)
        }
    }

    fn say(&self, sound: &[[f32; 2]], at: u64) -> Result<()> {
        unsafe {
            let buffer = MFCreateMemoryBuffer(sound.len() as u32 * 4)?;
            let mut to = std::ptr::null_mut();
            buffer.Lock(&mut to, None, None)?;
            for (i, both) in sound.iter().enumerate() {
                let whole = both.map(|s| (s.clamp(-1.0, 1.0) * 32767.0) as i16);
                (to as *mut [i16; 2]).add(i).write_unaligned(whole);
            }
            buffer.Unlock()?;
            buffer.SetCurrentLength(sound.len() as u32 * 4)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buffer)?;
            sample.SetSampleTime((at * SECOND / RATE) as i64)?;
            sample.SetSampleDuration((sound.len() as u64 * SECOND / RATE) as i64)?;
            self.writer.WriteSample(self.audio, &sample)
        }
    }
}

/// One that joins while the recording runs already.
fn open_late(mic: bool, heard: u64) -> Option<Ear> {
    let mut ear = Ear::open(mic).ok()?;
    ear.track = Track::from(heard);
    Some(ear)
}

/// Runs until it is told to end. True if the file is to be kept.
fn record(what: What, sound: bool, mic: bool, file: &Path, orders: &Receiver<Order>, went: &impl Fn(Went)) -> Result<bool> {
    let mut camera = Camera::open(what)?;
    let film = Film::open(&camera.device, file, camera.part[2], camera.part[3])?;
    let mut speakers = if sound { Ear::open(false).ok() } else { None };
    let mut mouth = if mic { Ear::open(true).ok() } else { None };
    // The first picture can take a moment.
    let begun = Instant::now();
    while !camera.seen && begun.elapsed() < Duration::from_secs(2) {
        camera.look()?;
        std::thread::sleep(Duration::from_millis(5));
    }
    went(Went::Started(camera.part[2], camera.part[3]));
    // `start` moves on while paused, so the time since then is the length of the video.
    let (mut start, mut paused) = (Instant::now(), None::<Instant>);
    let (mut pictures, mut heard) = (0u64, 0u64);
    let mut keep = None;
    while keep.is_none() {
        let next = start + Duration::from_nanos(pictures * 1_000_000_000 / FPS as u64);
        std::thread::sleep(if paused.is_some() { Duration::from_millis(30) } else { next.saturating_duration_since(Instant::now()).max(Duration::from_millis(1)) });
        while let Ok(order) = orders.try_recv() {
            match order {
                Order::Pause(true) => { paused.get_or_insert_with(Instant::now); }
                Order::Pause(false) => if let Some(since) = paused.take() { start += since.elapsed() },
                Order::Mic(on) => {
                    mouth = if on { open_late(true, heard) } else { None };
                }
                Order::End(wanted) => keep = Some(wanted),
            }
        }
        if camera.gone.try_recv().is_ok() {
            keep = Some(true);
        }
        let now = paused.unwrap_or_else(Instant::now).duration_since(start);
        let samples = (now.as_secs_f64() * RATE as f64) as u64;
        for (ear, is_mic) in [(&mut speakers, false), (&mut mouth, true)] {
            if ear.as_mut().is_some_and(|e| e.listen(samples, paused.is_some()).is_err()) {
                // Headphones were unplugged: go on with what Windows uses now.
                *ear = open_late(is_mic, heard);
            }
        }
        camera.look()?;
        if paused.is_some() && keep.is_none() {
            continue;
        }
        // Behind by more than a moment, such as after the PC was busy: the last picture fills the time.
        let due = now.as_nanos() as u64 * FPS as u64 / 1_000_000_000 + 1;
        while pictures < due {
            if camera.seen && !film.show(&camera, pictures)? {
                break;
            }
            pictures += 1;
        }
        let until = if keep.is_some() { samples } else { samples.saturating_sub(LATE) };
        if until > heard + RATE / 50 || (keep.is_some() && until > heard) {
            let mut out = vec![[0.0; 2]; (until - heard) as usize];
            for ear in [&mut speakers, &mut mouth].into_iter().flatten() {
                ear.track.mix_into(&mut out);
            }
            film.say(&out, heard)?;
            heard = until;
        }
    }
    let keep = keep == Some(true);
    if keep {
        unsafe { film.writer.Finalize()? };
    }
    Ok(keep)
}

/// Where recordings go: the person's Videos folder.
pub fn folder() -> PathBuf {
    super::shell::known(&windows::Win32::UI::Shell::FOLDERID_Videos).unwrap_or_default().join("Nova Desk")
}

/// Records the main display for a few seconds, to try it on a real PC. Gives the words to show.
pub fn trial(file: PathBuf) -> String {
    use windows::Win32::{Foundation::POINT, Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint}};
    let (tell, heard) = channel();
    let display = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) }.0 as isize;
    let recorder = Recorder::start(What::Display(display, None), true, false, file, move |w| { let _ = tell.send(w); });
    let mut out = String::new();
    let begun = Instant::now();
    while let Ok(went) = heard.recv_timeout(Duration::from_secs(20)) {
        match went {
            Went::Started(w, h) => {
                out += &format!("started {w}x{h} after {:?}\n", begun.elapsed());
                std::thread::sleep(Duration::from_secs(4));
                recorder.pause(true);
                std::thread::sleep(Duration::from_secs(2));
                recorder.pause(false);
                std::thread::sleep(Duration::from_secs(4));
                recorder.end(true);
            }
            Went::Done(file) => return out + &format!("done {file:?} after {:?}", begun.elapsed()),
            Went::Failed(why) => return out + &format!("failed {why}"),
        }
    }
    out + "no answer"
}
