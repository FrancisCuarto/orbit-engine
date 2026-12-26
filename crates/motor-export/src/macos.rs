//! The parts of a macOS app that change with each game: its details, its icon and its signature.
//!
//! Apple Silicon refuses programs whose signature does not match their files. The player ships as
//! an app signed without an identity ("ad hoc"), and such a signature is only a list of hashes: it
//! is enough to replace the ones of the two files that change, `Info.plist` and the list of
//! resources. That needs no Mac.

use base64::prelude::{Engine, BASE64_STANDARD};
use image::imageops::FilterType;
use image::DynamicImage;
use sha2::{Digest, Sha256};

use crate::png_bytes;

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n";

pub fn info_plist(title: &str, id: &str, program: &str) -> String {
    let title = xml(title);
    format!(
        "{HEAD}\
  <key>CFBundleName</key><string>{title}</string>\n\
  <key>CFBundleDisplayName</key><string>{title}</string>\n\
  <key>CFBundleIdentifier</key><string>online.ivorbitgames.game.{id}</string>\n\
  <key>CFBundleExecutable</key><string>{program}</string>\n\
  <key>CFBundleIconFile</key><string>icon</string>\n\
  <key>CFBundlePackageType</key><string>APPL</string>\n\
  <key>CFBundleShortVersionString</key><string>1.0</string>\n\
  <key>CFBundleVersion</key><string>1</string>\n\
  <key>LSMinimumSystemVersion</key><string>11.0</string>\n\
  <key>LSApplicationCategoryType</key><string>public.app-category.games</string>\n\
  <key>NSHighResolutionCapable</key><true/>\n\
</dict>\n</plist>\n"
    )
}

/// The icon in Apple's format: PNGs of several sizes, each with its code.
pub fn icns(icon: &DynamicImage) -> Vec<u8> {
    let mut body = Vec::new();
    for (code, side) in [
        (b"ic07", 128),
        (b"ic08", 256),
        (b"ic09", 512),
        (b"ic10", 1024),
    ] {
        let png = png_bytes(&icon.resize_exact(side, side, FilterType::Lanczos3));
        body.extend_from_slice(code);
        body.extend_from_slice(&(png.len() as u32 + 8).to_be_bytes());
        body.extend_from_slice(&png);
    }
    let mut out = b"icns".to_vec();
    out.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
    out.extend_from_slice(&body);
    out
}

/// `_CodeSignature/CodeResources`: the hash of every file in `Contents/Resources`, given by
/// their path from `Contents`.
pub fn code_resources(files: &[(String, &[u8])]) -> String {
    let mut files: Vec<_> = files.iter().collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = format!("{HEAD}<key>files</key><dict/>\n<key>files2</key>\n<dict>\n");
    for (path, bytes) in files {
        let hash = BASE64_STANDARD.encode(Sha256::digest(bytes));
        out.push_str(&format!(
            "<key>{}</key><dict><key>hash2</key><data>{hash}</data></dict>\n",
            xml(path)
        ));
    }
    out.push_str(RULES);
    out
}

/// The rules `codesign` writes itself: what is signed, and what may be missing or change.
const RULES: &str = r"</dict>
<key>rules</key>
<dict>
<key>^Resources/</key><true/>
<key>^version.plist$</key><true/>
</dict>
<key>rules2</key>
<dict>
<key>.*\.dSYM($|/)</key><dict><key>weight</key><real>11</real></dict>
<key>^(.*/)?\.DS_Store$</key><dict><key>omit</key><true/><key>weight</key><real>2000</real></dict>
<key>^.*</key><true/>
<key>^Info\.plist$</key><dict><key>omit</key><true/><key>weight</key><real>20</real></dict>
<key>^PkgInfo$</key><dict><key>omit</key><true/><key>weight</key><real>20</real></dict>
<key>^Resources/</key><dict><key>weight</key><real>20</real></dict>
<key>^embedded\.provisionprofile$</key><dict><key>weight</key><real>20</real></dict>
<key>^version\.plist$</key><dict><key>weight</key><real>20</real></dict>
</dict>
</dict>
</plist>
";

/// Puts the hashes of `info` (`Info.plist`) and `resources` (`CodeResources`) in the signature of
/// each architecture of `program`.
pub fn resign(program: &mut [u8], info: &[u8], resources: &[u8]) -> Result<(), String> {
    let u32_be = |b: &[u8], at: usize| -> Result<usize, String> {
        let word = b.get(at..at + 4).ok_or("the macOS player is cut short")?;
        Ok(u32::from_be_bytes(word.try_into().unwrap()) as usize)
    };
    let mut slices = Vec::new();
    if u32_be(program, 0)? == 0xcafe_babe {
        for i in 0..u32_be(program, 4)? {
            let arch = 8 + i * 20;
            slices.push((u32_be(program, arch + 8)?, u32_be(program, arch + 12)?));
        }
    } else {
        slices.push((0, program.len()));
    }
    for (at, size) in slices {
        let slice = at
            .checked_add(size)
            .and_then(|end| program.get_mut(at..end))
            .ok_or("the macOS player is cut short")?;
        resign_slice(slice, info, resources)?;
    }
    Ok(())
}

fn resign_slice(slice: &mut [u8], info: &[u8], resources: &[u8]) -> Result<(), String> {
    const SHORT: &str = "the macOS player is cut short";
    const MACH_O_64: u32 = 0xfeed_facf;
    const LC_CODE_SIGNATURE: u32 = 0x1d;
    const SIGNATURE: u32 = 0xfade_0cc0;
    const CODE_DIRECTORY: u32 = 0xfade_0c02;
    const IDENTITY: u32 = 0xfade_0b01;
    let le = |b: &[u8], at: usize| {
        b.get(at..at + 4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
            .ok_or(SHORT)
    };
    let be = |b: &[u8], at: usize| {
        b.get(at..at + 4)
            .map(|w| u32::from_be_bytes(w.try_into().unwrap()))
            .ok_or(SHORT)
    };
    if le(slice, 0)? != MACH_O_64 {
        return Err("the macOS player is not a program for this kind of Mac".into());
    }
    let mut command = 32;
    let mut signature = None;
    for _ in 0..le(slice, 16)? {
        if le(slice, command)? == LC_CODE_SIGNATURE {
            signature = Some(le(slice, command + 8)? as usize);
        }
        command += le(slice, command + 4)? as usize;
    }
    let signature = signature.ok_or("the macOS player is not signed")?;
    let blob = slice.get_mut(signature..).ok_or(SHORT)?;
    if be(blob, 0)? != SIGNATURE {
        return Err("the macOS player has an unknown signature".into());
    }
    let mut replaced = 0;
    for i in 0..be(blob, 8)? as usize {
        let part = be(blob, 12 + i * 8 + 4)? as usize;
        match be(blob, part)? {
            CODE_DIRECTORY => {
                let hashes = part + be(blob, part + 16)? as usize;
                let special = be(blob, part + 24)?;
                // Slot -1 is Info.plist and slot -3 the resources; 2 is SHA-256, of 32 bytes.
                if special < 3 || blob.get(part + 36..part + 38) != Some(&[32, 2]) {
                    return Err("the macOS player was not signed as an app".into());
                }
                for (slot, bytes) in [(1, info), (3, resources)] {
                    let at = hashes.checked_sub(slot * 32).ok_or(SHORT)?;
                    blob.get_mut(at..at + 32)
                        .ok_or(SHORT)?
                        .copy_from_slice(&Sha256::digest(bytes));
                }
                replaced += 1;
            }
            // Signed with a certificate: changing a hash would break it.
            IDENTITY if be(blob, part + 4)? > 8 => {
                return Err("the macOS player is signed with a certificate".into());
            }
            _ => {}
        }
    }
    if replaced == 0 {
        return Err("the macOS player was not signed as an app".into());
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The bytes of a Mach-O that `resign` reads: one command and an ad hoc signature.
    pub(crate) fn signed_program(architectures: usize) -> Vec<u8> {
        let mut slice = vec![0u8; 256];
        slice[..4].copy_from_slice(&0xfeed_facf_u32.to_le_bytes());
        slice[16] = 1; // commands
        slice[32] = 0x1d;
        slice[36] = 16;
        slice[40] = 64; // where the signature is
        let mut be = |at: usize, v: u32| slice[at..at + 4].copy_from_slice(&v.to_be_bytes());
        be(64, 0xfade_0cc0);
        be(64 + 8, 1);
        be(64 + 16, 20);
        let directory = 64 + 20;
        be(directory, 0xfade_0c02);
        be(directory + 16, 44 + 96); // hashes
        be(directory + 24, 3);
        slice[directory + 36] = 32;
        slice[directory + 37] = 2;
        if architectures == 1 {
            return slice;
        }
        let mut fat = 0xcafe_babe_u32.to_be_bytes().to_vec();
        fat.extend((architectures as u32).to_be_bytes());
        for i in 0..architectures {
            for v in [0, 0, 4096 * (i as u32 + 1), slice.len() as u32, 12] {
                fat.extend(v.to_be_bytes());
            }
        }
        for i in 0..architectures {
            fat.resize(4096 * (i + 1), 0);
            fat.extend(&slice);
        }
        fat
    }

    #[test]
    fn resign_changes_only_the_two_hashes_of_each_architecture() {
        for architectures in [1, 2] {
            let before = signed_program(architectures);
            let mut after = before.clone();
            resign(&mut after, b"info", b"resources").unwrap();
            let count = |hash: &[u8]| after.windows(32).filter(|w| *w == hash).count();
            assert_eq!(count(&Sha256::digest(b"info")), architectures);
            assert_eq!(count(&Sha256::digest(b"resources")), architectures);
            let changed = before.iter().zip(&after).filter(|(a, b)| a != b).count();
            assert!(changed <= architectures * 64);
        }
    }

    #[test]
    fn resign_refuses_what_it_does_not_know() {
        for bytes in [
            &b""[..],
            b"ELF, not a Mac program",
            &signed_program(1)[..100],
        ] {
            assert!(resign(&mut bytes.to_vec(), b"", b"").is_err());
        }
        let mut unsigned = signed_program(1);
        unsigned[32] = 0;
        assert!(resign(&mut unsigned, b"", b"").is_err());
    }

    #[test]
    fn titles_are_escaped() {
        let plist = info_plist("Ana & <Luis>", "a1", "p");
        assert!(plist.contains("Ana &amp; &lt;Luis&gt;"));
    }
}
