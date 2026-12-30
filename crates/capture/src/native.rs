use super::*;
use windows::{
    Devices::Enumeration::{DeviceClass, DeviceInformation},
    Media::{
        Capture::{Frames::*, *},
        Devices::{MediaDeviceControl, ZoomControl},
    },
    Storage::Streams::{Buffer, DataReader},
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::{Error, HSTRING, Result},
};

fn runtime<T>(f: impl FnOnce() -> Result<T>) -> Result<T> {
    // Each camera worker has its own MTA lifetime.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    let result = f();
    unsafe { RoUninitialize() };
    result
}
fn list() -> Result<Vec<(String, HSTRING)>> {
    let devices = DeviceInformation::FindAllAsyncDeviceClass(DeviceClass::VideoCapture)?.join()?;
    let mut result = Vec::new();
    for i in 0..devices.Size()? {
        let d = devices.GetAt(i)?;
        let id = d.Id()?;
        let key = id.to_string().to_lowercase();
        let mut name = d.Name()?.to_string();
        if let Some((_, tail)) = key.split_once("vid_")
            && let Some((vid, pid)) = tail.split_once("&pid_")
            && let Some(pid) = pid.get(..4)
        {
            name.push_str(&format!(" [{vid}:{pid}]"))
        }
        let mut label = name.clone();
        let mut n = 1;
        while result.iter().any(|(s, _)| s == &label) {
            n += 1;
            label = format!("{name} #{n}")
        }
        result.push((label, id))
    }
    Ok(result)
}
pub fn devices() -> Result<Vec<String>> {
    runtime(|| Ok(list()?.into_iter().map(|x| x.0).collect()))
}
fn mode(fmt: &MediaFrameFormat) -> Result<Mode> {
    let v = fmt.VideoFormat()?;
    let rate = fmt.FrameRate()?;
    Ok(Mode(
        v.Width()? as usize,
        v.Height()? as usize,
        (rate.Numerator()? as f64 / rate.Denominator()?.max(1) as f64).round() as u32,
        fmt.Subtype()?.to_string(),
    ))
}
fn read(name: &'static str, c: &MediaDeviceControl) -> Result<Control> {
    let caps = c.Capabilities()?;
    let mut value = 0.;
    let mut auto = false;
    if !caps.Supported()? || !c.TryGetValue(&mut value)? {
        return Err(Error::empty());
    }
    let automatic = (caps.AutoModeSupported().unwrap_or(false)
        && c.TryGetAuto(&mut auto).unwrap_or(false))
    .then_some(auto);
    Ok(Control {
        name,
        min: caps.Min()?,
        max: caps.Max()?,
        step: caps.Step()?,
        value,
        automatic,
    })
}
fn zoom_info(z: &ZoomControl) -> Result<Control> {
    if !z.Supported()? {
        return Err(Error::empty());
    }
    let min = z.Min()? as f64;
    let max = z.Max()? as f64;
    let step = z.Step()? as f64;
    Ok(Control {
        name: "Hardware zoom",
        min,
        max,
        step: if step == 0. { (max - min) / 100. } else { step },
        value: z.Value()? as f64,
        automatic: None,
    })
}
fn run(
    label: &str,
    want: Mode,
    q: super::Frames,
    tx: &mpsc::Sender<Event>,
    rx: mpsc::Receiver<Change>,
) -> Result<()> {
    let id = list()?
        .into_iter()
        .find(|d| d.0 == label)
        .ok_or_else(Error::empty)?
        .1;
    let init = MediaCaptureInitializationSettings::new()?;
    init.SetVideoDeviceId(&id)?;
    init.SetStreamingCaptureMode(StreamingCaptureMode::Video)?;
    init.SetMemoryPreference(MediaCaptureMemoryPreference::Cpu)?;
    let camera = MediaCapture::new()?;
    camera.InitializeWithSettingsAsync(&init)?.join()?;
    let source = camera
        .FrameSources()?
        .into_iter()
        .filter_map(|e| e.Value().ok())
        .filter(|s| s.Info().and_then(|i| i.SourceKind()).ok() == Some(MediaFrameSourceKind::Color))
        .max_by_key(|s| {
            s.Info().and_then(|i| i.MediaStreamType()).ok() == Some(MediaStreamType::VideoRecord)
        })
        .ok_or_else(Error::empty)?;
    let mut all = vec![];
    for fmt in source.SupportedFormats()? {
        if let Ok(m) = mode(&fmt)
            && m.2 > 0
            && m.0 > 0
            && m.1 > 0
            && m.0 <= 7680
            && m.1 <= 4320
            && !all.iter().any(|(v, _)| v == &m)
        {
            all.push((m, fmt))
        }
    }
    let options: Vec<_> = all.iter().map(|(m, _)| m.clone()).collect();
    if let Some((_, fmt)) = all.iter().find(|(m, _)| *m == want)
        && mode(&source.CurrentFormat()?)? != want
    {
        source.SetFormatAsync(fmt)?.join()?
    }
    let current = mode(&source.CurrentFormat()?)?;
    if current.0 == 0 || current.1 == 0 || current.0 > 7680 || current.1 > 4320 || current.2 == 0 {
        return Err(Error::new(
            windows::core::HRESULT(-1),
            "Invalid camera format",
        ));
    }
    let ctrl = camera.VideoDeviceController()?;
    let mut controls = vec![];
    for (name, c) in [
        ("Hardware zoom", ctrl.Zoom()),
        ("Focus", ctrl.Focus()),
        ("Exposure", ctrl.Exposure()),
        ("Brightness", ctrl.Brightness()),
        ("Contrast", ctrl.Contrast()),
        ("White balance", ctrl.WhiteBalance()),
    ] {
        if let Ok(c) = c
            && let Ok(v) = read(name, &c)
            && v.valid()
        {
            controls.push((v, c))
        }
    }
    // Some UVC drivers expose only the newer ZoomControl interface.
    let mut capabilities: Vec<_> = controls.iter().map(|x| x.0.clone()).collect();
    let mut zoom = None;
    if !capabilities.iter().any(|v| v.name == "Hardware zoom")
        && let Ok(z) = ctrl.ZoomControl()
        && let Ok(v) = zoom_info(&z)
        && v.valid()
    {
        capabilities.push(v);
        zoom = Some(z);
    }
    let reader = camera
        .CreateFrameReaderWithSubtypeAsync(&source, &HSTRING::from("BGRA8"))?
        .join()?;
    // Wake on frame arrival without filling an unbounded callback queue.
    let (wake, ready) = mpsc::sync_channel(1);
    let token =
        reader.FrameArrived(&windows::Foundation::TypedEventHandler::new(move |_, _| {
            let _ = wake.try_send(());
            Ok(())
        }))?;
    let status = reader.StartAsync()?.join()?;
    if status != MediaFrameReaderStartStatus::Success {
        return Err(Error::new(
            windows::core::HRESULT(-1),
            format!("Reader status {}", status.0),
        ));
    }
    let _ = tx.send(Event::Ready(current.clone(), options, capabilities));
    let bytes = current.0 * current.1 * 4;
    let buffer = Buffer::Create(bytes as u32)?;
    loop {
        match rx.try_recv() {
            Err(mpsc::TryRecvError::Disconnected) => break,
            Ok(Change(index, value, auto)) => {
                if index == controls.len()
                    && let Some(z) = &zoom
                {
                    if z.SetValue(value as f32).is_err() {
                        let _ = tx.send(Event::Notice("Zoom rejected by camera".into()));
                    }
                    if let Ok(v) = zoom_info(z) {
                        let _ = tx.send(Event::Update(index, v));
                    }
                } else if let Some((v, c)) = controls.get_mut(index) {
                    let ok = match auto {
                        Some(b) => c.TrySetAuto(b),
                        None => c.TrySetValue(value),
                    };
                    if !ok.unwrap_or(false) {
                        let _ = tx.send(Event::Notice(format!("{} rejected by camera", v.name)));
                    }
                    if let Ok(actual) = read(v.name, c) {
                        *v = actual;
                        let _ = tx.send(Event::Update(index, v.clone()));
                    }
                }
            }
            _ => {}
        }
        if ready
            .recv_timeout(std::time::Duration::from_millis(30))
            .is_err()
        {
            continue;
        }
        let Ok(frame) = reader.TryAcquireLatestFrame() else {
            continue;
        };
        let bitmap = frame.VideoMediaFrame()?.SoftwareBitmap()?;
        if bitmap.PixelWidth()? as usize == current.0 && bitmap.PixelHeight()? as usize == current.1
        {
            bitmap.CopyToBuffer(&buffer)?;
            let mut pixels = vec![0; bytes];
            DataReader::FromBuffer(&buffer)?.ReadBytes(&mut pixels)?;
            for p in pixels.as_chunks_mut::<4>().0 {
                p.swap(0, 2);
                p[3] = 255
            }
            q.lock().unwrap().push(Arc::new(pixels));
        }
        bitmap.Close()?;
        frame.Close()?;
    }
    reader.RemoveFrameArrived(token)?;
    reader.StopAsync()?.join()?;
    reader.Close()?;
    camera.Close()
}
pub fn start(label: String, want: Mode, frames: super::Frames) -> Stream {
    let (tx, events) = mpsc::channel();
    let (change, rx) = mpsc::channel();
    let q = frames.clone();
    let worker = thread::spawn(move || {
        static SESSION: Mutex<()> = Mutex::new(());
        let started = std::time::Instant::now();
        let _session = loop {
            if rx
                .try_recv()
                .is_err_and(|e| e == mpsc::TryRecvError::Disconnected)
            {
                return;
            }
            match SESSION.try_lock() {
                Ok(lock) => break lock,
                Err(std::sync::TryLockError::Poisoned(e)) => break e.into_inner(),
                Err(_) if started.elapsed().as_secs() >= 2 => {
                    let _ = tx.send(Event::Failed("Previous camera session still busy".into()));
                    return;
                }
                Err(_) => thread::sleep(std::time::Duration::from_millis(40)),
            }
        };
        if let Err(e) = runtime(|| run(&label, want, q, &tx, rx)) {
            let _ = tx.send(Event::Failed(format!("Windows camera: {e}")));
        }
    });
    Stream {
        frames,
        child: None,
        events,
        change: Some(change),
        worker: Some(worker),
    }
}
