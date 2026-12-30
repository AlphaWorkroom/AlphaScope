use scope_capture::*;
use std::{fs, process::Command, sync::Arc};
#[test]
fn still_roundtrip() {
    let dir = std::env::temp_dir();
    for png in [false, true] {
        let path = snap(
            dir.clone(),
            png,
            Mode(64, 48, 30, "RGB".into()),
            Arc::new(vec![255; 64 * 48 * 4]),
        )
        .unwrap();
        assert_eq!(image::image_dimensions(&path).unwrap(), (64, 48));
        assert!(thumbnail(&path).is_some());
        fs::remove_file(path).unwrap();
    }
}
#[test]
#[ignore = "requires FFmpeg"]
fn movie_roundtrip() {
    for mp4 in [false, true] {
        let rec = record(std::env::temp_dir(), mp4, Mode(64, 48, 30, "RGB".into()));
        for i in 0..15 {
            rec.tx.send(Arc::new(vec![i * 10; 64 * 48 * 4])).unwrap()
        }
        drop(rec.tx);
        let path = rec.result.join().unwrap().unwrap();
        let output =
            Command::new(std::env::var_os("ALPHASCOPE_FFMPEG").unwrap_or_else(|| "ffmpeg".into()))
                .args(["-v", "error", "-i"])
                .arg(&path)
                .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"])
                .output()
                .unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout.len(), 15 * 64 * 48 * 4);
        assert!(thumbnail(&path).is_some());
        fs::remove_file(path).unwrap();
    }
}
