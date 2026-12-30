use super::*;
fn parse(s: &str) -> Option<(String, Control)> {
    if s.contains("read-only")
        || s.contains("inactive")
        || s.contains("disabled")
        || s.contains("grabbed")
    {
        return None;
    }
    let key = s.split_whitespace().next()?;
    let name = match key {
        "zoom_absolute" => "Hardware zoom",
        "focus_absolute" => "Focus",
        "exposure_absolute" | "exposure_time_absolute" => "Exposure",
        "brightness" => "Brightness",
        "contrast" => "Contrast",
        "white_balance_temperature" => "White balance",
        _ => return None,
    };
    let number = |prefix: &str| {
        s.split_whitespace()
            .find_map(|p| p.strip_prefix(prefix)?.parse::<f64>().ok())
    };
    let control = Control {
        name,
        min: number("min=")?,
        max: number("max=")?,
        value: number("value=")?,
        step: number("step=")?,
        automatic: None,
    };
    control.valid().then(|| (key.to_owned(), control))
}
#[cfg(target_os = "linux")]
pub fn attach(stream: &mut Stream, id: String, mode: Mode) {
    let (send, events) = mpsc::channel();
    let (change, rx) = mpsc::channel();
    stream.events = events;
    stream.change = Some(change);
    stream.worker = Some(thread::spawn(move || {
        let call = |flag: &str| {
            Command::new("v4l2-ctl")
                .args(["-d", &id, flag])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        };
        let Some(list) = call("--list-ctrls") else {
            return;
        };
        let mut controls: Vec<_> = list.lines().filter_map(parse).collect();
        let _ = send.send(Event::Ready(
            mode,
            System.modes(&id),
            controls.iter().map(|x| x.1.clone()).collect(),
        ));
        while let Ok(Change(i, v, None)) = rx.recv() {
            if let Some((key, c)) = controls.get_mut(i) {
                if (c.min..=c.max).contains(&v)
                    && call(&format!("--set-ctrl={key}={v:.0}")).is_some()
                {
                    c.value = v
                } else {
                    let _ = send.send(Event::Notice(format!("{} rejected by camera", c.name)));
                }
                let _ = send.send(Event::Update(i, c.clone()));
            }
        }
    }));
}
#[test]
fn only_writable_controls() {
    let line = "zoom_absolute 0x009a090d (int) : min=100 max=500 step=10 default=100 value=120";
    assert_eq!(parse(line).unwrap().1.value, 120.);
    assert!(parse(&format!("{line} flags=inactive")).is_none());
    assert!(parse(&format!("{line} flags=read-only")).is_none());
}
