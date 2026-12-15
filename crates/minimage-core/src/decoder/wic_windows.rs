use crate::decoder::fast_raster::FastRasterOutput;
use crate::decoder::orientation::{apply_exif_orientation, read_exif_orientation};

/// Hardware-accelerated Windows Imaging Component (WIC) decoder.
/// Automatically leverages Windows 11 native HEIF/HEVC, AV1 (AVIF), WebP, and Camera RAW extensions.
#[cfg(target_os = "windows")]
pub fn decode_via_windows_wic(bytes: &[u8], label: &'static str) -> Result<FastRasterOutput, String> {
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICImagingFactory,
        WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };

    thread_local! {
        static WIC_FACTORY: std::cell::RefCell<Option<IWICImagingFactory>> = const { std::cell::RefCell::new(None) };
    }

    let factory: IWICImagingFactory = WIC_FACTORY.with(|cell| -> Result<IWICImagingFactory, String> {
        if let Some(existing) = cell.borrow().as_ref() {
            return Ok(existing.clone());
        }
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let created: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| format!("WIC factory init failed: {e}"))?;
            *cell.borrow_mut() = Some(created.clone());
            Ok(created)
        }
    })?;

    unsafe {

        let stream = factory
            .CreateStream()
            .map_err(|e| format!("WIC stream create failed: {e}"))?;
        stream
            .InitializeFromMemory(bytes)
            .map_err(|e| format!("WIC InitializeFromMemory failed: {e}"))?;

        let decoder = factory
            .CreateDecoderFromStream(
                &stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            )
            .map_err(|e| {
                format!(
                    "WIC codec unavailable for {label} ({e}). Install Windows HEIF/HEVC or AV1 Video Extension from Microsoft Store."
                )
            })?;

        let frame = decoder
            .GetFrame(0)
            .map_err(|e| format!("WIC GetFrame(0) failed: {e}"))?;

        let mut raw_w = 0u32;
        let mut raw_h = 0u32;
        frame
            .GetSize(&mut raw_w, &mut raw_h)
            .map_err(|e| format!("WIC GetSize failed: {e}"))?;

        if raw_w == 0 || raw_h == 0 {
            return Err("WIC decoded image has zero dimensions".to_string());
        }

        let converter = factory
            .CreateFormatConverter()
            .map_err(|e| format!("WIC CreateFormatConverter failed: {e}"))?;

        converter
            .Initialize(
                &frame,
                &GUID_WICPixelFormat32bppRGBA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .map_err(|e| format!("WIC FormatConverter init failed: {e}"))?;

        let stride = raw_w
            .checked_mul(4)
            .ok_or_else(|| "WIC stride overflow".to_string())?;
        let total = (stride as usize)
            .checked_mul(raw_h as usize)
            .ok_or_else(|| "WIC buffer overflow".to_string())?;
        let mut rgba = vec![0u8; total];

        converter
            .CopyPixels(std::ptr::null(), stride, &mut rgba)
            .map_err(|e| format!("WIC CopyPixels failed: {e}"))?;

        // Windows 11 WIC HEIF/AV1 codecs already honor ISO-BMFF container `irot` rotation;
        // re-applying EXIF orientation on HEIC/AVIF would double-rotate portrait smartphone photos!
        let (w, h, oriented) = if matches!(label, "wic-heic-hw" | "wic-avif-hw") {
            (raw_w, raw_h, rgba)
        } else {
            let orientation = read_exif_orientation(bytes);
            apply_exif_orientation(rgba, raw_w, raw_h, orientation)
        };

        Ok(FastRasterOutput {
            width: w,
            height: h,
            rgba: oriented,
            decoder_name: label,
            bit_depth: 8,
            has_alpha: true,
        })
    }
}

#[cfg(not(target_os = "windows"))]
pub fn decode_via_windows_wic(_bytes: &[u8], label: &'static str) -> Result<FastRasterOutput, String> {
    Err(format!("Windows WIC ({label}) is only available on Windows"))
}
