// SPDX-License-Identifier: Apache-2.0
//! Draws the window icon into the build folder, and the Windows program icon when needed.

#[allow(dead_code)]
#[path = "../xtask/src/icon.rs"]
mod icon;

fn main() {
    println!("cargo:rerun-if-changed=../xtask/src/icon.rs");
    println!("cargo:rerun-if-changed=build.rs");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("icon.rgba"), icon::draw(128, icon::Shape::Rounded)).unwrap();
    #[cfg(windows)]
    windows_icon(&out);
}

#[cfg(windows)]
fn windows_icon(out: &std::path::Path) {
    let path = out.join("app.ico");
    std::fs::write(&path, ico(&[16, 24, 32, 48, 64])).unwrap();
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(path.to_str().unwrap())
        .set("ProductName", "BirdieBeat")
        .set("FileDescription", "BirdieBeat")
        .set("LegalCopyright", "Apache-2.0");
    resource.compile().unwrap();
}

/// An ICO file of plain 32-bit bitmaps.
#[cfg(windows)]
fn ico(sizes: &[u32]) -> Vec<u8> {
    let mut head = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut body = Vec::new();
    for &size in sizes {
        let pixels = icon::draw(size, icon::Shape::Rounded);
        let mask = (size.div_ceil(32) * 4 * size) as usize;
        let start = 6 + 16 * sizes.len() + body.len();
        let length = 40 + pixels.len() + mask;
        head.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        head.extend((length as u32).to_le_bytes());
        head.extend((start as u32).to_le_bytes());
        for v in [40, size, size * 2, 1 | 32 << 16, 0, pixels.len() as u32, 0, 0, 0, 0] {
            body.extend(v.to_le_bytes());
        }
        for row in pixels.chunks(size as usize * 4).rev() {
            for p in row.chunks(4) {
                body.extend([p[2], p[1], p[0], p[3]]);
            }
        }
        body.extend(vec![0; mask]);
    }
    head.extend(body);
    head
}
