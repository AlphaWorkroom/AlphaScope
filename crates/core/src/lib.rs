use directories::{ProjectDirs, UserDirs};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub folder: PathBuf,
    pub camera: String,
    pub mode: String,
    pub dark: bool,
    pub grid: bool,
    pub reticle: bool,
    pub mirror: bool,
    pub turn: usize,
    pub language: String,
    pub png: bool,
    pub mp4: bool,
    pub shortcuts: [String; 5],
}
impl Default for Settings {
    fn default() -> Self {
        let user = UserDirs::new();
        Self {
            folder: user
                .as_ref()
                .map(|u| u.picture_dir().unwrap_or(u.home_dir()).to_owned())
                .unwrap_or_default()
                .join("AlphaScope"),
            camera: String::new(),
            mode: String::new(),
            dark: true,
            grid: false,
            reticle: false,
            mirror: false,
            turn: 0,
            language: "English".into(),
            png: false,
            mp4: true,
            shortcuts: ["Space", "R", "Plus", "Minus", "Num0"].map(String::from),
        }
    }
}
impl Settings {
    fn path() -> PathBuf {
        ProjectDirs::from("com", "Alpha Workroom", "AlphaScope")
            .map(|p| p.config_dir().to_owned())
            .unwrap_or_default()
            .join("settings.json")
    }
    pub fn load() -> Self {
        fs::read(Self::path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) -> io::Result<()> {
        let p = Self::path();
        fs::create_dir_all(p.parent().unwrap())?;
        let tmp = p.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, p)
    }
}
pub fn reserve(folder: &Path, ext: &str) -> io::Result<(PathBuf, fs::File)> {
    if !matches!(ext, "jpg" | "png" | "mp4" | "avi") {
        return Err(io::Error::other("Unsupported format"));
    }
    fs::create_dir_all(folder)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    for n in 0..1000 {
        let p = folder.join(format!("AlphaScope-{stamp}-{n:03}.{ext}"));
        match fs::File::create_new(&p) {
            Ok(f) => return Ok((p, f)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("No free filename"))
}
pub struct Ring<T> {
    data: VecDeque<T>,
    limit: usize,
}
impl<T> Ring<T> {
    pub fn new(limit: usize) -> Self {
        assert!(limit > 0);
        Self {
            data: VecDeque::with_capacity(limit),
            limit,
        }
    }
    pub fn push(&mut self, t: T) {
        if self.data.len() == self.limit {
            self.data.pop_front();
        }
        self.data.push_back(t)
    }
    pub fn latest(&mut self) -> Option<T> {
        let t = self.data.pop_back();
        self.data.clear();
        t
    }
}
#[derive(Default, PartialEq, Debug, Clone, Copy)]
pub enum State {
    #[default]
    Preview,
    Recording,
    Finishing,
}
impl State {
    pub fn transition(self, next: Self) -> Self {
        match (self, next) {
            (Self::Preview, Self::Recording)
            | (Self::Recording, Self::Finishing)
            | (_, Self::Preview) => next,
            _ => self,
        }
    }
}
pub fn transform([mut x, y]: [f32; 2], mirror: bool, turn: usize) -> [f32; 2] {
    if mirror {
        x = -x
    }
    match turn % 4 {
        0 => [x, y],
        1 => [-y, x],
        2 => [-x, -y],
        _ => [y, -x],
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transitions() {
        use State::*;
        assert_eq!(Preview.transition(Finishing), Preview);
        assert_eq!(
            Preview
                .transition(Recording)
                .transition(Finishing)
                .transition(Recording),
            Finishing
        );
        assert_eq!(Finishing.transition(Preview), Preview)
    }
    #[test]
    fn backpressure() {
        let mut r = Ring::new(2);
        for i in 0..100 {
            r.push(i)
        }
        assert_eq!(r.data.len(), 2);
        assert_eq!(r.latest(), Some(99));
        assert_eq!(r.latest(), None)
    }
    #[test]
    fn geometry() {
        assert_eq!(transform([2., 3.], true, 1), [-3., -2.]);
        let mut p = [1., 2.];
        for _ in 0..4 {
            p = transform(p, false, 1)
        }
        assert_eq!(p, [1., 2.])
    }
    #[test]
    fn files() {
        let dir = std::env::temp_dir().join(format!("scope-test-{}", std::process::id()));
        let a = reserve(&dir, "png").unwrap().0;
        let b = reserve(&dir, "png").unwrap().0;
        assert_ne!(a, b);
        assert_eq!(a.extension().unwrap(), "png");
        assert!(reserve(&a, "jpg").is_err());
        assert!(reserve(&dir, "../x").is_err());
        fs::remove_file(a).unwrap();
        fs::remove_file(b).unwrap();
        fs::remove_dir(dir).unwrap()
    }
}
