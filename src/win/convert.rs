//! Turns pictures, sound and video into other formats with what Windows already has. The original is never touched.
use super::wide;
use crate::convert::{is_picture, result};
use image::{DynamicImage, ImageFormat, RgbaImage, codecs::jpeg::JpegEncoder, metadata::Orientation};
use std::{fs, io::BufWriter, path::{Path, PathBuf}};
use windows::{
    Media::{MediaProperties::*, Transcoding::MediaTranscoder},
    Storage::StorageFile,
    Win32::{
        Foundation::GENERIC_READ,
        Graphics::Imaging::*,
        System::{Com::{StructuredStorage::{PROPVARIANT, PropVariantToUInt32WithDefault}, *}, WinRT::{RO_INIT_MULTITHREADED, RoInitialize}},
    },
    core::{Ref, w},
};

/// Returns the new file. `tell` hears how far it is, from 0 to 1. Takes as long as it takes, so give it a thread of its own.
pub fn convert(from: &Path, to: &str, tell: impl Fn(f32) + Send + 'static) -> Option<PathBuf> {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let out = result(from, to);
    // Made here first, so that only a file of our own is ever removed.
    let file = fs::File::create_new(&out).ok()?;
    let done = if is_picture(from) {
        picture(from).and_then(|p| save(p, to, file).ok())
    } else {
        drop(file);
        media(from, &out, to, tell).ok()
    };
    if done.is_none() {
        let _ = fs::remove_file(&out);
    }
    done.map(|_| out)
}

fn picture(path: &Path) -> Option<DynamicImage> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let frame = wic.CreateDecoderFromFilename(&wide(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
        // Phones save a photo sideways and only note how it was held.
        let held = frame.GetMetadataQueryReader().ok().and_then(|facts| {
            let mut note = PROPVARIANT::default();
            facts.GetMetadataByName(w!("/app1/ifd/{ushort=274}"), &mut note).ok()?;
            Orientation::from_exif(PropVariantToUInt32WithDefault(&note, 1) as u8)
        });
        let plain = wic.CreateFormatConverter().ok()?;
        plain.Initialize(&frame, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let (mut w, mut h) = (0, 0);
        plain.GetSize(&mut w, &mut h).ok()?;
        let mut dots = vec![0; w as usize * h as usize * 4];
        plain.CopyPixels(std::ptr::null(), w * 4, &mut dots).ok()?;
        let mut out = DynamicImage::ImageRgba8(RgbaImage::from_raw(w, h, dots)?);
        out.apply_orientation(held.unwrap_or(Orientation::NoTransforms));
        Some(out)
    }
}

fn save(picture: DynamicImage, to: &str, file: fs::File) -> image::ImageResult<()> {
    let mut file = BufWriter::new(file);
    if to != "JPG" {
        return picture.write_to(&mut file, ImageFormat::Png);
    }
    // A JPG can't be see-through, so what was gets white behind it.
    let mut flat = picture.into_rgba8();
    for p in flat.pixels_mut() {
        let a = p[3] as u32;
        for c in 0..3 {
            p[c] = ((p[c] as u32 * a + 255 * (255 - a)) / 255) as u8;
        }
    }
    JpegEncoder::new_with_quality(&mut file, 92).encode_image(&DynamicImage::ImageRgba8(flat).into_rgb8())
}

fn media(from: &Path, out: &Path, to: &str, tell: impl Fn(f32) + Send + 'static) -> windows::core::Result<()> {
    let open = |path: &Path| StorageFile::GetFileFromPathAsync(&wide(path))?.join();
    let sound = AudioEncodingQuality::High;
    let wanted = match to {
        "MP3" => MediaEncodingProfile::CreateMp3(sound),
        "M4A" => MediaEncodingProfile::CreateM4a(sound),
        "WAV" => MediaEncodingProfile::CreateWav(sound),
        _ => MediaEncodingProfile::CreateMp4(VideoEncodingQuality::Auto),
    }?;
    let ready = MediaTranscoder::new()?.PrepareFileTranscodeAsync(&open(from)?, &open(out)?, &wanted)?.join()?;
    if !ready.CanTranscode()? {
        return Err(windows::Win32::Foundation::E_FAIL.into());
    }
    let work = ready.TranscodeAsync()?;
    work.SetProgress(&windows_future::AsyncActionProgressHandler::new(move |_, now: Ref<f64>| {
        tell(*now as f32 / 100.0);
        Ok(())
    }))?;
    work.join()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_go_both_ways_and_the_original_stays() {
        let folder = std::env::temp_dir().join(format!("nova-desk-pictures-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let first = folder.join("a.png");
        RgbaImage::from_fn(40, 20, |x, _| image::Rgba(if x < 20 { [200, 30, 30, 255] } else { [0, 0, 0, 0] })).save(&first).unwrap();
        let before = fs::read(&first).unwrap();
        let jpg = convert(&first, "JPG", |_| ()).unwrap();
        let png = convert(&jpg, "PNG", |_| ()).unwrap();
        assert_eq!((jpg.file_name().unwrap(), png.file_name().unwrap()), ("a.jpg".as_ref(), "a (2).png".as_ref()));
        let end = image::open(&png).unwrap().into_rgb8();
        assert_eq!(end.dimensions(), (40, 20));
        assert!(end[(5, 10)][0] > 180 && end[(5, 10)][1] < 60 && end[(35, 10)][1] > 245);
        assert_eq!(fs::read(&first).unwrap(), before);
        // Something that only looks like a picture leaves nothing behind.
        fs::write(folder.join("b.png"), "no").unwrap();
        assert!(convert(&folder.join("b.png"), "JPG", |_| ()).is_none() && !folder.join("b.jpg").exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
