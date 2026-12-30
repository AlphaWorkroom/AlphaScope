use scope_core::{Ring, reserve};
use std::{
    io::{self, Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, mpsc},
    thread,
};
#[cfg(windows)]
mod native;
#[cfg(any(test, target_os = "linux"))]
mod v4l;
#[derive(Clone, Debug)]
pub struct Control {
    pub name: &'static str,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub value: f64,
    pub automatic: Option<bool>,
}
impl Control {
    pub fn valid(&self) -> bool {
        self.min.is_finite()
            && self.max.is_finite()
            && self.min < self.max
            && self.step.is_finite()
            && self.step > 0.
            && self.step <= self.max - self.min
            && (self.min..=self.max).contains(&self.value)
    }
}
pub struct Change(pub usize, pub f64, pub Option<bool>);
#[derive(Debug)]
pub enum Event {
    Ready(Mode, Vec<Mode>, Vec<Control>),
    Update(usize, Control),
    Notice(String),
    Failed(String),
}
pub fn family(label: &str) -> Option<&'static str> {
    let l = label.to_lowercase();
    [
        ("dino-lite", "Dino-Lite"),
        ("dinolite", "Dino-Lite"),
        ("dino-eye", "Dino-Eye"),
        ("andonstar", "Andonstar"),
        ("plugable", "Plugable"),
        ("celestron", "Celestron"),
        ("touptek", "ToupTek"),
        ("amscope", "AmScope"),
        ("hayear", "Hayear"),
        ("jiusion", "Jiusion"),
        ("05e3:f12b", "Generic USB camera"),
        ("microscope", "USB microscope"),
    ]
    .into_iter()
    .find(|(k, _)| l.contains(k))
    .map(|x| x.1)
}
#[derive(Clone, PartialEq, Debug)]
pub struct Mode(pub usize, pub usize, pub u32, pub String);
impl Mode {
    pub fn from_label(s: &str) -> Option<Self> {
        let (size, rest) = s.split_once(" @ ")?;
        let (w, h) = size.split_once(" × ")?;
        let (fps, format) = rest.split_once("fps | ")?;
        Some(Self(
            w.parse().ok()?,
            h.parse().ok()?,
            fps.parse().ok()?,
            format.into(),
        ))
    }
    pub fn label(&self) -> String {
        if self.0 == 0 {
            return "Automatic".into();
        }
        format!(
            "{} × {} @ {}fps | {}",
            self.0,
            self.1,
            self.2,
            match self.3.as_str() {
                "yuyv422" => "YUY2",
                "mjpeg" => "MJPEG",
                s => s,
            }
        )
    }
}
pub type Pixels = Arc<Vec<u8>>;
pub type Frames = Arc<Mutex<Ring<Pixels>>>;
fn ff() -> Command {
    let mut c = Command::new(std::env::var_os("ALPHASCOPE_FFMPEG").unwrap_or_else(|| {
        std::env::current_exe()
            .ok()
            .map(|p| p.with_file_name(format!("ffmpeg{}", std::env::consts::EXE_SUFFIX)))
            .filter(|p| p.is_file())
            .map(PathBuf::into_os_string)
            .unwrap_or_else(|| "ffmpeg".into())
    }));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    c.arg("-hide_banner");
    c
}
fn probe(args: &[&str]) -> io::Result<String> {
    Ok(String::from_utf8_lossy(&ff().args(args).output()?.stderr).into_owned())
}
pub trait Camera {
    fn devices(&self) -> io::Result<Vec<String>>;
    fn modes(&self, id: &str) -> Vec<Mode>;
    fn start(&self, id: &str, m: &Mode) -> io::Result<Stream>;
}
pub struct System;
fn parse_devices(log: &str, mac: bool) -> Vec<String> {
    if mac {
        return log
            .split("AVFoundation video devices:")
            .nth(1)
            .unwrap_or("")
            .split("AVFoundation audio devices:")
            .next()
            .unwrap_or("")
            .lines()
            .filter_map(|l| l.split_once("] [").map(|(_, s)| s.replace("] ", " · ")))
            .collect();
    }
    log.lines()
        .filter(|l| l.contains("(video)") || l.contains("(none)"))
        .filter_map(|l| l.split('"').nth(1).map(String::from))
        .collect()
}
fn dshow_modes(log: &str) -> Vec<Mode> {
    let mut modes = vec![];
    for l in log.lines() {
        let Some(fmt) = l.split_whitespace().find_map(|v| {
            v.strip_prefix("pixel_format=")
                .or_else(|| v.strip_prefix("vcodec="))
        }) else {
            continue;
        };
        for s in l.split(" s=").skip(1) {
            if let Some((size, rate)) = s.split_once(" fps=")
                && let Some((w, h)) = size.split_once('x')
                && let (Ok(w), Ok(h), Ok(f)) = (
                    w.parse::<usize>(),
                    h.parse::<usize>(),
                    rate.split_whitespace().next().unwrap_or("").parse::<f32>(),
                )
            {
                let m = Mode(w, h, f.round() as u32, fmt.into());
                if (1..=120).contains(&m.2) && !modes.contains(&m) {
                    modes.push(m)
                }
            }
        }
    }
    modes
}
impl Camera for System {
    fn devices(&self) -> io::Result<Vec<String>> {
        if cfg!(target_os = "linux") {
            ff().arg("-version").output()?;
            return Ok(std::fs::read_dir("/dev")?
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with("video"))
                .map(|e| {
                    let node = e.path().display().to_string();
                    let name = std::fs::read_to_string(
                        std::path::Path::new("/sys/class/video4linux")
                            .join(e.file_name())
                            .join("name"),
                    )
                    .unwrap_or_default();
                    format!("{node} · {}", name.trim())
                })
                .collect());
        }
        #[cfg(windows)]
        if let Ok(list) = native::devices()
            && !list.is_empty()
        {
            return Ok(list);
        }
        let mac = cfg!(target_os = "macos");
        Ok(parse_devices(
            &probe(&[
                "-list_devices",
                "true",
                "-f",
                if mac { "avfoundation" } else { "dshow" },
                "-i",
                if mac { "" } else { "dummy" },
            ])?,
            mac,
        ))
    }
    fn modes(&self, id: &str) -> Vec<Mode> {
        #[cfg(windows)]
        if id.contains(" [") {
            return vec![Mode(0, 0, 30, "Automatic".into())];
        }
        if cfg!(windows) {
            let modes = dshow_modes(
                &probe(&[
                    "-f",
                    "dshow",
                    "-list_options",
                    "true",
                    "-i",
                    &format!("video={id}"),
                ])
                .unwrap_or_default(),
            );
            if !modes.is_empty() {
                return modes;
            }
        }
        let mut v = vec![];
        for (x, y) in [(640, 480), (1280, 720), (1920, 1080), (3840, 2160)] {
            for f in [30, 60, 15] {
                for fmt in ["Auto", "mjpeg", "yuyv422"] {
                    if cfg!(target_os = "macos") && fmt == "mjpeg" {
                        continue;
                    }
                    v.push(Mode(x, y, f, fmt.into()))
                }
            }
        }
        v
    }
    fn start(&self, id: &str, m: &Mode) -> io::Result<Stream> {
        #[cfg(target_os = "linux")]
        let id = id.split_whitespace().next().unwrap_or(id);
        let frames = Frames::new(Mutex::new(Ring::new(3)));
        let q = frames.clone();
        let Mode(w, h, f, fmt) = m.clone();
        #[cfg(windows)]
        if id.contains(" [") {
            return Ok(native::start(id.to_owned(), m.clone(), frames));
        }
        let mut c = ff();
        let win = cfg!(windows);
        let automatic = win && fmt == "Driver default";
        let mac = cfg!(target_os = "macos");
        c.args([
            "-loglevel",
            "error",
            "-f",
            if win {
                "dshow"
            } else if mac {
                "avfoundation"
            } else {
                "v4l2"
            },
        ]);
        if !automatic {
            c.args([
                "-video_size",
                &format!("{w}x{h}"),
                "-framerate",
                &f.to_string(),
            ]);
        }
        if !automatic && fmt != "Auto" {
            c.args([
                if win && fmt == "mjpeg" {
                    "-vcodec"
                } else if win || mac {
                    "-pixel_format"
                } else {
                    "-input_format"
                },
                &fmt,
            ]);
        }
        let input = if win {
            format!("video={id}")
        } else if mac {
            format!("{}:none", id.split_whitespace().next().unwrap_or(""))
        } else {
            id.into()
        };
        let mut child = c
            .args([
                "-i",
                &input,
                "-an",
                "-vf",
                &format!("scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2"),
                "-pix_fmt",
                "rgba",
                "-f",
                "rawvideo",
                "pipe:1",
            ])
            .stdout(Stdio::piped())
            .stdin(Stdio::null())
            .spawn()?;
        let mut out = child.stdout.take().unwrap();
        thread::spawn(move || {
            loop {
                let mut b = vec![0; w * h * 4];
                if out.read_exact(&mut b).is_err() {
                    break;
                }
                q.lock().unwrap().push(Arc::new(b))
            }
        });
        let stream = Stream {
            frames,
            child: Some(child),
            events: mpsc::channel().1,
            change: None,
            worker: None,
        };
        #[cfg(target_os = "linux")]
        let stream = {
            let mut s = stream;
            v4l::attach(&mut s, id.into(), m.clone());
            s
        };
        Ok(stream)
    }
}
pub struct Stream {
    frames: Frames,
    child: Option<Child>,
    pub events: mpsc::Receiver<Event>,
    pub change: Option<mpsc::Sender<Change>>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Stream {
    pub fn latest(&self) -> Option<Pixels> {
        self.frames.lock().unwrap().latest()
    }
    pub fn failed(&mut self) -> bool {
        self.worker
            .as_ref()
            .is_some_and(|w| w.is_finished() && self.child.is_none())
            || self
                .child
                .as_mut()
                .is_some_and(|c| c.try_wait().ok().flatten().is_some())
    }
}
impl Drop for Stream {
    fn drop(&mut self) {
        self.change.take();
        if let Some(j) = self.worker.take() {
            thread::spawn(move || {
                let _ = j.join();
            });
        }
        if let Some(c) = &mut self.child {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}
pub fn thumbnail(path: &std::path::Path) -> Option<image::RgbaImage> {
    if matches!(path.extension()?.to_str()?, "avi" | "mp4") {
        let out = ff()
            .args([
                "-nostdin",
                "-loglevel",
                "error",
                "-protocol_whitelist",
                "file,pipe",
                "-i",
            ])
            .arg(path)
            .args([
                "-frames:v",
                "1",
                "-vf",
                "scale=640:480:force_original_aspect_ratio=decrease",
                "-c:v",
                "png",
                "-f",
                "image2pipe",
                "pipe:1",
            ])
            .output()
            .ok()?;
        return image::load_from_memory(&out.stdout)
            .ok()
            .map(|img| img.to_rgba8());
    }
    let img = image::open(path).ok()?;
    Some(img.thumbnail(640, 480).to_rgba8())
}
pub fn snap(dir: PathBuf, png: bool, m: Mode, data: Pixels) -> io::Result<PathBuf> {
    let (path, file) = reserve(&dir, if png { "png" } else { "jpg" })?;
    let result = (|| {
        let mut out = io::BufWriter::new(file);
        let buf = image::RgbaImage::from_raw(m.0 as u32, m.1 as u32, (*data).clone())
            .ok_or(io::Error::other("Invalid frame"))?;
        let img = image::DynamicImage::ImageRgba8(buf);
        if png {
            img.write_to(&mut out, image::ImageFormat::Png)
        } else {
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95)
                .encode_image(&img.to_rgb8())
        }
        .map_err(io::Error::other)?;
        out.flush()
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&path);
        return Err(e);
    }
    Ok(path)
}
pub struct Recorder {
    pub tx: mpsc::SyncSender<Pixels>,
    pub result: thread::JoinHandle<io::Result<PathBuf>>,
}
pub fn record(dir: PathBuf, mp4: bool, m: Mode) -> Recorder {
    let (tx, rx) = mpsc::sync_channel::<Pixels>(3);
    let result = thread::spawn(move || {
        let (path, file) = reserve(&dir, if mp4 { "mp4" } else { "avi" })?;
        drop(file);
        let run = || -> io::Result<()> {
            let mut child = ff()
                .args([
                    "-loglevel",
                    "error",
                    "-y",
                    "-f",
                    "rawvideo",
                    "-pixel_format",
                    "rgba",
                    "-video_size",
                    &format!("{}x{}", m.0, m.1),
                    "-framerate",
                    &m.2.to_string(),
                    "-i",
                    "pipe:0",
                    "-an",
                    "-c:v",
                    if mp4 { "mpeg4" } else { "mjpeg" },
                    "-q:v",
                    "3",
                    "-pix_fmt",
                    if mp4 { "yuv420p" } else { "yuvj422p" },
                ])
                .arg(&path)
                .stdin(Stdio::piped())
                .spawn()?;
            let mut pipe = child.stdin.take().unwrap();
            let mut n = 0;
            for frame in rx {
                if pipe.write_all(&frame).is_err() {
                    break;
                }
                n += 1
            }
            drop(pipe);
            if child.wait()?.success() && n > 0 {
                Ok(())
            } else {
                Err(io::Error::other(
                    "Recording failed. Check FFmpeg codecs and disk space.",
                ))
            }
        };
        if let Err(e) = run() {
            let _ = std::fs::remove_file(path);
            return Err(e);
        }
        Ok(path)
    });
    Recorder { tx, result }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn devices() {
        assert_eq!(
            parse_devices("[dshow] \"USB 2\" (video)\n[dshow] \"Mic\" (audio)", false),
            ["USB 2"]
        );
        assert_eq!(
            parse_devices(
                "AVFoundation video devices:\n[AV] [0] Scope\nAVFoundation audio devices:",
                true
            ),
            ["0 · Scope"]
        )
    }
    #[test]
    fn modes() {
        assert_eq!(
            dshow_modes("pixel_format=yuyv422 min s=640x480 fps=5 max s=640x480 fps=30").len(),
            2
        )
    }
    #[test]
    fn recognition() {
        let m = Mode(1920, 1080, 30, "MJPG".into());
        assert_eq!(Mode::from_label(&m.label()), Some(m));
        assert_eq!(
            family("USB 2.0 Camera [05e3:f12b]"),
            Some("Generic USB camera")
        );
        assert_eq!(family("Dino-Lite AM"), Some("Dino-Lite"));
        assert_eq!(family("Integrated Webcam"), None)
    }
    #[test]
    fn hardware_ranges() {
        let mut c = Control {
            name: "Focus",
            value: 1.,
            min: 1.,
            max: 1.,
            step: 1.,
            automatic: None,
        };
        assert!(!c.valid());
        c.max = 20.;
        assert!(c.valid());
        c.step = 0.;
        assert!(!c.valid())
    }
}
