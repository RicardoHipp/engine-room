//! Programmsymbole als RGBA-Bild.

use std::path::Path;

use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits,
    HBITMAP,
};
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};
use windows::core::PCWSTR;

use super::{initialize_com, wide};

#[derive(Clone, Debug)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    /// Nicht vormultipliziert.
    pub rgba: Vec<u8>,
}

pub fn of_file(path: &Path) -> Option<Image> {
    initialize_com();
    let path = wide(path);
    let mut info = SHFILEINFOW::default();
    let found = unsafe {
        SHGetFileInfoW(
            PCWSTR(path.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if found == 0 || info.hIcon.is_invalid() {
        return None;
    }
    let image = from_icon(info.hIcon);
    let _ = unsafe { DestroyIcon(info.hIcon) };
    image
}

fn bitmap_pixels(bitmap: HBITMAP, width: i32, height: i32) -> Option<Vec<u8>> {
    let mut description = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // von oben nach unten
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    unsafe {
        let context = CreateCompatibleDC(None);
        let lines = GetDIBits(
            context,
            bitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut description,
            DIB_RGB_COLORS,
        );
        let _ = DeleteDC(context);
        (lines == height).then_some(pixels)
    }
}

fn from_icon(icon: HICON) -> Option<Image> {
    let mut info = ICONINFO::default();
    unsafe { GetIconInfo(icon, &mut info) }.ok()?;
    let convert = || {
        let mut bitmap = windows::Win32::Graphics::Gdi::BITMAP::default();
        let read = unsafe {
            windows::Win32::Graphics::Gdi::GetObjectW(
                info.hbmColor.into(),
                size_of_val(&bitmap) as i32,
                Some(std::ptr::from_mut(&mut bitmap).cast()),
            )
        };
        if read == 0 || bitmap.bmWidth <= 0 || bitmap.bmHeight <= 0 || bitmap.bmWidth > 256 {
            return None;
        }
        let mut pixels = bitmap_pixels(info.hbmColor, bitmap.bmWidth, bitmap.bmHeight)?;
        // Alte Symbole ohne Alphakanal: die Maske entscheidet über die Durchsicht.
        let mask = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[3] == 0)
            .then(|| bitmap_pixels(info.hbmMask, bitmap.bmWidth, bitmap.bmHeight))
            .flatten();
        for (index, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            pixel.swap(0, 2); // BGRA → RGBA
            if let Some(mask) = &mask {
                pixel[3] = if mask[index * 4] == 0 { 255 } else { 0 };
            }
        }
        Some(Image { width: bitmap.bmWidth as usize, height: bitmap.bmHeight as usize, rgba: pixels })
    };
    let image = convert();
    unsafe {
        let _ = DeleteObject(info.hbmColor.into());
        let _ = DeleteObject(info.hbmMask.into());
    }
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_the_explorer_icon() {
        let root = std::env::var("SystemRoot").unwrap();
        let image = of_file(&Path::new(&root).join("explorer.exe")).unwrap();
        assert!(image.width >= 16);
        assert_eq!(image.rgba.len(), image.width * image.height * 4);
        assert!(image.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
    }
}
