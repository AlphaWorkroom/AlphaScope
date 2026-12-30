use scope_capture::*;
#[test]
#[ignore = "Needs the local USB microscope"]
fn usb_camera() {
    let devices = std::thread::spawn(|| System.devices())
        .join()
        .unwrap()
        .unwrap();
    println!("Devices: {devices:?}");
    let label = devices
        .iter()
        .find(|s| s.contains("05e3:f12b") || s.starts_with("USB 2.0 Camera"))
        .expect("USB camera missing");
    let m = System.modes(label)[0].clone();
    let stream = System.start(label, &m).unwrap();
    for _ in 0..100 {
        for e in stream.events.try_iter() {
            println!("{e:?}");
            if matches!(e, Event::Failed(_)) {
                panic!("Camera access failed")
            }
        }
        if let Some(frame) = stream.latest() {
            assert!(!frame.is_empty());
            println!("Received {} bytes", frame.len());
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100))
    }
    panic!("No video frames")
}
