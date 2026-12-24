//! The fonts of the WebGPU previews (issue 490): a small part of the faces
//! that draw the same text with the `bundled-fonts` feature. The site builds
//! without that feature, because its Chinese characters are about 11 MB.
//! `scripts/subset-font.py --latin` makes the files.

/// The fonts that the previews register: Regular, Medium and Bold, then the
/// fallback. The first one names the default family, and the next two add their
/// weights to it. The last one draws letters that they lack, such as Greek.
pub const FONTS: &[&[u8]] = &[
    include_bytes!("../../../crates/surface-wgpu/assets/NotoSansCJKtc-Regular-Latin.otf"),
    include_bytes!("../../../crates/surface-wgpu/assets/NotoSansCJKtc-Medium-Latin.otf"),
    include_bytes!("../../../crates/surface-wgpu/assets/NotoSansCJKtc-Bold-Latin.otf"),
    include_bytes!("../../../crates/surface-wgpu/assets/Tuffy-Letters.ttf"),
];
