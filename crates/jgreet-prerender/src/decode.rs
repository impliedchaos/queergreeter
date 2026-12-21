//! GIF to [`Clip`]: decode with memory and size limits, composite frames
//! properly (offsets, transparency, disposal), shrink to fit `max` pixels.

use std::fs::File;
use std::io::{BufReader, Cursor, Read};
use std::num::NonZeroU64;
use std::path::Path;

use gif::{ColorOutput, DecodeOptions, DisposalMethod, MemoryLimit};
use jgreet_anim::clip::{self, Clip, Frame, resize_rgb};

/// Refuse GIFs whose logical screen is bigger than this.
const MAX_SCREEN: u16 = 4096;
/// Decoder memory limit per frame buffer.
const DECODE_LIMIT: u64 = 256 << 20;
/// GIF delay 0 (or missing) is commonly played as 100 ms.
const DEFAULT_DELAY_MS: u32 = 100;

/// Fits `w` x `h` inside `max` x `max`, keeping the aspect; never enlarges.
pub fn fit(w: usize, h: usize, max: usize) -> (usize, usize) {
    let s = (max as f64 / w as f64).min(max as f64 / h as f64).min(1.0);
    (
        ((w as f64 * s).round() as usize).max(1),
        ((h as f64 * s).round() as usize).max(1),
    )
}

/// Largest GIF accepted on standard input.
const MAX_STDIN: u64 = 64 << 20;

/// Decodes `path` (`-` = standard input) into a clip at most `max` pixels on
/// its longer side. Returns the clip and any warnings (e.g. frames dropped).
pub fn gif_to_clip(path: &Path, max: usize) -> Result<(Clip, Vec<String>), String> {
    if path == Path::new("-") {
        let mut buf = Vec::new();
        std::io::stdin()
            .take(MAX_STDIN + 1)
            .read_to_end(&mut buf)
            .map_err(|e| format!("stdin: {e}"))?;
        if buf.len() as u64 > MAX_STDIN {
            return Err(format!("stdin: GIF over {} MiB", MAX_STDIN >> 20));
        }
        return decode(Cursor::new(buf), max);
    }
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    decode(BufReader::new(file), max)
}

fn decode<R: Read>(input: R, max: usize) -> Result<(Clip, Vec<String>), String> {
    let mut opts = DecodeOptions::new();
    opts.set_color_output(ColorOutput::RGBA);
    opts.set_memory_limit(MemoryLimit::Bytes(
        NonZeroU64::new(DECODE_LIMIT).expect("non-zero"),
    ));
    let mut dec = opts
        .read_info(input)
        .map_err(|e| format!("not a readable GIF: {e}"))?;

    let (sw, sh) = (dec.width(), dec.height());
    if sw == 0 || sh == 0 || sw > MAX_SCREEN || sh > MAX_SCREEN {
        return Err(format!(
            "GIF screen {sw}x{sh} out of range (max {MAX_SCREEN})"
        ));
    }
    let (sw, sh) = (sw as usize, sh as usize);
    let (dw, dh) = fit(sw, sh, max.clamp(1, clip::MAX_SIDE as usize));
    let mut warnings = Vec::new();

    // RGBA canvas; alpha 0 = nothing drawn yet (shows as background).
    let mut canvas = vec![0u8; sw * sh * 4];
    let mut frames = Vec::new();
    let frame_bytes = 4 + dw * dh * 3;
    loop {
        let f = match dec.read_next_frame() {
            Ok(Some(f)) => f,
            Ok(None) => break,
            Err(e) if !frames.is_empty() => {
                warnings.push(format!("stopped at a broken frame: {e}"));
                break;
            }
            Err(e) => return Err(format!("can't decode: {e}")),
        };
        if frames.len() as u32 >= clip::MAX_FRAMES {
            warnings.push(format!(
                "more than {} frames; the rest dropped",
                clip::MAX_FRAMES
            ));
            break;
        }
        if 16 + (frames.len() + 1) * frame_bytes > clip::MAX_BYTES as usize {
            warnings.push(format!(
                "clip would pass {} MiB after {} frames; the rest dropped (try a smaller --max)",
                clip::MAX_BYTES >> 20,
                frames.len()
            ));
            break;
        }
        let saved = (f.dispose == DisposalMethod::Previous).then(|| canvas.clone());
        let (fx, fy, fw, fh) = (
            f.left as usize,
            f.top as usize,
            f.width as usize,
            f.height as usize,
        );

        // Draw the frame's opaque pixels onto the canvas (clipped to it).
        for y in 0..fh {
            let cy = fy + y;
            if cy >= sh {
                break;
            }
            for x in 0..fw {
                let cx = fx + x;
                if cx >= sw {
                    break;
                }
                let s = (y * fw + x) * 4;
                if f.buffer.get(s + 3).copied().unwrap_or(0) == 0 {
                    continue;
                }
                let d = (cy * sw + cx) * 4;
                canvas[d..d + 3].copy_from_slice(&f.buffer[s..s + 3]);
                canvas[d + 3] = 255;
            }
        }

        // Snapshot as RGB (undrawn = black = background), shrink, keep.
        let rgb: Vec<u8> = canvas
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| {
                if p[3] == 0 {
                    [0, 0, 0]
                } else {
                    [p[0], p[1], p[2]]
                }
            })
            .collect();
        let delay = match f.delay as u32 * 10 {
            0 => DEFAULT_DELAY_MS,
            d => d,
        };
        frames.push(Frame {
            delay_ms: delay,
            rgb: resize_rgb(&rgb, sw, sh, dw, dh),
        });

        // Then dispose, ready for the next frame.
        match f.dispose {
            DisposalMethod::Background => {
                for y in fy..(fy + fh).min(sh) {
                    for x in fx..(fx + fw).min(sw) {
                        canvas[(y * sw + x) * 4..][..4].fill(0);
                    }
                }
            }
            DisposalMethod::Previous => {
                if let Some(s) = saved {
                    canvas = s;
                }
            }
            DisposalMethod::Any | DisposalMethod::Keep => {}
        }
    }
    if frames.is_empty() {
        return Err("GIF has no frames".into());
    }
    let clip = Clip {
        width: dw as u16,
        height: dh as u16,
        frames,
    };
    clip.validate()?;
    Ok((clip, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::borrow::Cow;

    /// Writes a 4x2 two-frame GIF: frame 1 all red, frame 2 a blue pixel at
    /// (1,0) on top (Keep), delays 50 and 0 (-> default) centiseconds.
    fn write_test_gif(path: &Path) {
        let palette = [255, 0, 0, 0, 0, 255, 0, 0, 0];
        let mut file = File::create(path).unwrap();
        let mut enc = gif::Encoder::new(&mut file, 4, 2, &palette).unwrap();
        let mut f1 = gif::Frame {
            width: 4,
            height: 2,
            delay: 5,
            ..Default::default()
        };
        f1.buffer = Cow::Owned(vec![0; 8]);
        f1.dispose = DisposalMethod::Keep;
        enc.write_frame(&f1).unwrap();
        let mut f2 = gif::Frame {
            left: 1,
            top: 0,
            width: 1,
            height: 1,
            delay: 0,
            ..Default::default()
        };
        f2.buffer = Cow::Owned(vec![1]);
        enc.write_frame(&f2).unwrap();
    }

    #[test]
    fn decodes_composites_and_shrinks() {
        let dir =
            std::env::temp_dir().join(format!("jgreet-prerender-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("t.gif");
        write_test_gif(&p);

        let (c, w) = gif_to_clip(&p, 100).unwrap();
        assert!(w.is_empty(), "{w:?}");
        assert_eq!((c.width, c.height, c.frames.len()), (4, 2, 2));
        assert_eq!(c.frames[0].delay_ms, 50);
        assert_eq!(c.frames[1].delay_ms, DEFAULT_DELAY_MS);
        assert_eq!(&c.frames[1].rgb[0..3], &[255, 0, 0]); // red kept
        assert_eq!(&c.frames[1].rgb[3..6], &[0, 0, 255]); // blue on top

        let (small, _) = gif_to_clip(&p, 2).unwrap();
        assert_eq!((small.width, small.height), (2, 1));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn rejects_non_gifs() {
        let dir = std::env::temp_dir().join(format!("jgreet-prerender-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("x.gif");
        std::fs::write(&p, b"definitely not a gif").unwrap();
        assert!(gif_to_clip(&p, 100).is_err());
        assert!(gif_to_clip(&dir.join("missing.gif"), 100).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn fit_keeps_aspect_and_never_enlarges() {
        assert_eq!(fit(400, 200, 100), (100, 50));
        assert_eq!(fit(10, 20, 100), (10, 20));
        assert_eq!(fit(1000, 1, 10), (10, 1));
    }
}
